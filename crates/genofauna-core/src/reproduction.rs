//! Reproduction sexuée, croisement NEAT et spéciation émergente (étape 10a).
//!
//! Ce module est pur et déterministe :
//! - `ConfigReproduction` est **inactif par défaut** (`actif = false`), afin
//!   que toutes les empreintes historiques des étapes 1 à 9b restent intactes ;
//! - `distance_genetique` mesure l'écart anatomique, écologique et neuronal
//!   entre deux génomes ;
//! - `croiser_genomes` combine deux parents à la manière de NEAT en alignant
//!   les câbles par leur clé canonique `(source, cible)` ;
//! - `RegistreEspeces` suit les espèces biologiques vivantes dans un `Monde`
//!   en ordre strictement déterministe (sans jamais itérer sur une `HashMap`).

use std::collections::{BTreeMap, BTreeSet};

use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::cerveau::PlasticiteLocale;
use crate::creature::Creature;
use crate::genome::{
    CableGene, Cote, Genome, MODULATEURS_INTERNES_MAX, Machoire, Morphologie, NeuroneCache,
    PaireDeplaceurs, RefNeurone, ReglePlasticiteCable,
};
use crate::rng::Generateur;

/// Paramètres de la reproduction sexuée et de la spéciation (section `[reproduction]`).
///
/// Inactif par défaut (`actif = false`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigReproduction {
    /// Active la reproduction sexuée sur rencontre et le suivi des espèces.
    pub actif: bool,
    /// Distance maximale (u) entre deux adultes pour s'accoupler.
    pub rayon_accouplement: f32,
    /// Distance génétique maximale pour appartenir à la même espèce et pouvoir
    /// se reproduire ensemble.
    pub seuil_speciation: f32,
    /// Énergie de réserve minimale du partenaire B pour accepter l'accouplement.
    pub seuil_energie_partenaire: f32,
    /// Fraction `[0 ; 1]` du prix de naissance payée par le partenaire B
    /// (le parent A paie le complément exact `prix - part_b`).
    pub part_cout_parent_b: f32,
    /// Si la population de l'îlot est ≤ ce seuil et qu'aucun partenaire
    /// compatible n'est à portée, un adulte isolé peut recourir à un repli
    /// asexué facultatif avec `proba_repli_asexue`. `0` = jamais de repli.
    pub repli_asexue_seuil_pop: u32,
    /// Probabilité de repli asexué par pas quand aucun partenaire n'est trouvé
    /// sous `repli_asexue_seuil_pop`.
    pub proba_repli_asexue: f32,
    /// Poids des traits corporels (taille, force, mâchoire, yeux) dans la
    /// distance génétique.
    pub poids_corps: f32,
    /// Poids des traits écologiques (régime, aquatique, vol, nocturne,
    /// carapace, DeltaNet) dans la distance génétique.
    pub poids_ecologie: f32,
    /// Poids des câbles disjoints/excédentaires (topologie NEAT).
    pub poids_topologie: f32,
    /// Poids de l'écart moyen des poids synaptiques sur les câbles homologues.
    pub poids_poids: f32,
}

impl Default for ConfigReproduction {
    fn default() -> Self {
        Self {
            actif: false,
            rayon_accouplement: 12.0,
            seuil_speciation: 1.2,
            seuil_energie_partenaire: 45.0,
            part_cout_parent_b: 0.5,
            repli_asexue_seuil_pop: 12,
            proba_repli_asexue: 0.05,
            poids_corps: 0.8,
            poids_ecologie: 2.0,
            poids_topologie: 1.0,
            poids_poids: 0.35,
        }
    }
}

impl ConfigReproduction {
    /// Vérifie la cohérence des paramètres de reproduction sexuée.
    pub fn valider(&self) -> Result<(), String> {
        if !self.rayon_accouplement.is_finite() || self.rayon_accouplement <= 0.0 {
            return Err(
                "reproduction.rayon_accouplement doit être strictement positif".to_string(),
            );
        }
        if !self.seuil_speciation.is_finite() || self.seuil_speciation <= 0.0 {
            return Err("reproduction.seuil_speciation doit être strictement positif".to_string());
        }
        if !self.seuil_energie_partenaire.is_finite() || self.seuil_energie_partenaire < 0.0 {
            return Err("reproduction.seuil_energie_partenaire doit être ≥ 0".to_string());
        }
        if !self.part_cout_parent_b.is_finite() || !(0.0..=1.0).contains(&self.part_cout_parent_b) {
            return Err("reproduction.part_cout_parent_b doit être dans [0 ; 1]".to_string());
        }
        if !self.proba_repli_asexue.is_finite() || !(0.0..=1.0).contains(&self.proba_repli_asexue) {
            return Err("reproduction.proba_repli_asexue doit être dans [0 ; 1]".to_string());
        }
        for (nom, val) in [
            ("reproduction.poids_corps", self.poids_corps),
            ("reproduction.poids_ecologie", self.poids_ecologie),
            ("reproduction.poids_topologie", self.poids_topologie),
            ("reproduction.poids_poids", self.poids_poids),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 (valeur actuelle : {val})"));
            }
        }
        Ok(())
    }
}

/// Clé canonique et ordonnée d'un câble neuronal pour l'alignement NEAT.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CleNeurone {
    Entree(u32, u8, u8),
    Interne(u8),
    Sortie(u8),
    Cri,
    Niche,
    SignalA,
    SignalB,
    ActionOutil,
    MemoirePorte,
    MemoireValEcrire0,
    MemoireValEcrire1,
    Prehension,
    Impulsion,
    Liaison,
    VocalBande0,
    VocalBande1,
    VocalBande2,
    Cache(u32),
}

impl CleNeurone {
    fn depuis(r: RefNeurone) -> Self {
        let cote_u8 = |c: Cote| match c {
            Cote::Gauche => 0,
            Cote::Droite => 1,
        };
        match r {
            RefNeurone::Entree { paire, cote, canal } => Self::Entree(paire, cote_u8(cote), canal),
            RefNeurone::Interne { etat } => Self::Interne(etat.rang() as u8),
            RefNeurone::Sortie { cote } => Self::Sortie(cote_u8(cote)),
            RefNeurone::Cri => Self::Cri,
            RefNeurone::Niche => Self::Niche,
            RefNeurone::SignalA => Self::SignalA,
            RefNeurone::SignalB => Self::SignalB,
            RefNeurone::ActionOutil => Self::ActionOutil,
            RefNeurone::MemoirePorte => Self::MemoirePorte,
            RefNeurone::MemoireValEcrire0 => Self::MemoireValEcrire0,
            RefNeurone::MemoireValEcrire1 => Self::MemoireValEcrire1,
            RefNeurone::Prehension => Self::Prehension,
            RefNeurone::Impulsion => Self::Impulsion,
            RefNeurone::Liaison => Self::Liaison,
            RefNeurone::VocalBande0 => Self::VocalBande0,
            RefNeurone::VocalBande1 => Self::VocalBande1,
            RefNeurone::VocalBande2 => Self::VocalBande2,
            RefNeurone::Cache { id } => Self::Cache(id),
        }
    }
}

type CleCable = (CleNeurone, CleNeurone);

/// Distance génétique symétrique, déterministe et ≥ 0 entre deux génomes.
///
/// Combine :
/// 1. Anatomie (rayon, force motrice, mâchoire, paires d'yeux) ;
/// 2. Niche écologique (régime, aquatique, vol, vision nocturne, carapace, DeltaNet) ;
/// 3. Topologie NEAT (proportion de câbles actifs disjoints) et écart moyen
///    de poids sur les câbles homologues.
pub fn distance_genetique(a: &Genome, b: &Genome, cfg: &ConfigReproduction) -> f32 {
    // 1. Anatomie
    let d_rayon = (a.rayon - b.rayon).abs() / 1.5;
    let d_force = (a.paire_deplaceurs.force - b.paire_deplaceurs.force).abs();
    let d_machoire = match (&a.machoire, &b.machoire) {
        (None, None) => 0.0,
        (Some(_), None) | (None, Some(_)) => 0.5,
        (Some(ma), Some(mb)) => (ma.taille - mb.taille).abs() / 1.5,
    };
    let d_yeux = (a.paires_yeux.len() as f32 - b.paires_yeux.len() as f32).abs() / 2.0;
    let d_corps = cfg.poids_corps * 0.25 * (d_rayon + d_force + d_machoire + d_yeux);

    // 2. Niche écologique
    let d_eco = cfg.poids_ecologie
        * ((a.regime - b.regime).abs()
            + 0.9 * (a.aquatique - b.aquatique).abs()
            + 0.9 * (a.vol - b.vol).abs()
            + 0.35 * (a.vision_nocturne - b.vision_nocturne).abs()
            + 0.35 * (a.carapace - b.carapace).abs()
            + 0.25 * (a.plasticite_delta - b.plasticite_delta).abs()
            + 0.25 * (a.camouflage - b.camouflage).abs()
            + 0.25 * (a.venin - b.venin).abs()
            + 0.25 * (a.plasticite_hebb - b.plasticite_hebb).abs()
            + 0.25 * (a.memoire_sociale - b.memoire_sociale).abs());

    // 3. Topologie & poids NEAT (câbles actifs alignés par (source, cible))
    // Tampons réutilisés par thread (zéro allocation après chauffe, tri stable
    // + fusion linéaire strictement équivalente à deux `BTreeMap`).
    type EntreeCable = (CleCable, f32);
    type PaireTamponsCables = (Vec<EntreeCable>, Vec<EntreeCable>);
    thread_local! {
        static TAMPON_CABLES: std::cell::RefCell<PaireTamponsCables> =
            const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
    }

    fn remplir_cables_tries(g: &Genome, buf: &mut Vec<EntreeCable>) {
        buf.clear();
        for c in &g.cables {
            if c.actif {
                buf.push((
                    (CleNeurone::depuis(c.source), CleNeurone::depuis(c.cible)),
                    c.poids,
                ));
            }
        }
        if buf.len() <= 1 {
            return;
        }
        buf.sort_by_key(|&(cle, _)| cle);
        // Déduplication conservant la dernière occurrence (identique à `BTreeMap::insert`).
        let mut ecriture = 0usize;
        for lecture in 1..buf.len() {
            if buf[lecture].0 == buf[ecriture].0 {
                buf[ecriture].1 = buf[lecture].1;
            } else {
                ecriture += 1;
                buf[ecriture] = buf[lecture];
            }
        }
        buf.truncate(ecriture + 1);
    }

    let (d_topo, d_poids) = TAMPON_CABLES.with(|cell| {
        let mut tampons = cell.borrow_mut();
        let (ref mut va, ref mut vb) = *tampons;
        remplir_cables_tries(a, va);
        remplir_cables_tries(b, vb);

        let n_max = va.len().max(vb.len()).max(1) as f32;
        let mut disjoints = 0usize;
        let mut communs = 0usize;
        let mut somme_diff_poids = 0.0f32;

        let mut ia = 0usize;
        let mut ib = 0usize;
        while ia < va.len() && ib < vb.len() {
            match va[ia].0.cmp(&vb[ib].0) {
                std::cmp::Ordering::Equal => {
                    communs += 1;
                    somme_diff_poids += (va[ia].1 - vb[ib].1).abs();
                    ia += 1;
                    ib += 1;
                }
                std::cmp::Ordering::Less => {
                    disjoints += 1;
                    ia += 1;
                }
                std::cmp::Ordering::Greater => {
                    disjoints += 1;
                    ib += 1;
                }
            }
        }
        disjoints += (va.len() - ia) + (vb.len() - ib);

        let d_topo = cfg.poids_topologie * (disjoints as f32 / n_max);
        let d_poids = if communs > 0 {
            cfg.poids_poids * (somme_diff_poids / communs as f32)
        } else {
            0.0
        };
        (d_topo, d_poids)
    });

    (d_corps + d_eco + d_topo + d_poids).max(0.0)
}

/// Recombine un trait continu : 40 % parent A, 40 % parent B, 20 % moyenne.
#[inline]
fn croiser_f32(a: f32, b: f32, rng: &mut Generateur) -> f32 {
    let u: f32 = rng.random();
    if u < 0.4 {
        a
    } else if u < 0.8 {
        b
    } else {
        0.5 * (a + b)
    }
}

/// Croisement génétique déterministe à la NEAT entre deux parents compatibles.
///
/// - `a_plus_fort` désigne le parent dont les gènes topologiques disjoints /
///   excédentaires et la structure d'organes de référence sont hérités ;
/// - les câbles homologues `(source, cible)` présents chez les deux parents
///   sont hérités aléatoirement (50/50) de l'un ou l'autre ;
/// - les traits continus (corps, niche écologique, morphologie 3D) sont
///   recombinés entre les deux parents ;
/// - puisque l'ensemble des arcs `(source, cible)` retenus est un sous-ensemble
///   de ceux du parent le plus fort, le graphe reste acyclique dès que ce
///   parent l'est (hors mode CTRNN récurrent).
pub fn croiser_genomes(
    parent_a: &Genome,
    parent_b: &Genome,
    a_plus_fort: bool,
    rng: &mut Generateur,
) -> Genome {
    let (fort, faible) = if a_plus_fort {
        (parent_a, parent_b)
    } else {
        (parent_b, parent_a)
    };

    // 1. Paires d'yeux : structure du parent fort, géométrie croisée si même ID chez faible.
    let mut paires_yeux = fort.paires_yeux.clone();
    for oeil in &mut paires_yeux {
        if let Some(autre) = faible.paires_yeux.iter().find(|p| p.id == oeil.id) {
            oeil.angle = croiser_f32(oeil.angle, autre.angle, rng);
            oeil.portee = croiser_f32(oeil.portee, autre.portee, rng);
            oeil.demi_angle = croiser_f32(oeil.demi_angle, autre.demi_angle, rng);
        }
    }
    let ids_yeux: BTreeSet<u32> = paires_yeux.iter().map(|p| p.id).collect();

    // 2. Déplaceurs & mâchoire
    let paire_deplaceurs = PaireDeplaceurs {
        id: fort.paire_deplaceurs.id,
        force: croiser_f32(
            fort.paire_deplaceurs.force,
            faible.paire_deplaceurs.force,
            rng,
        ),
    };
    let machoire = match (&fort.machoire, &faible.machoire) {
        (Some(mf), Some(mb)) => Some(Machoire {
            taille: croiser_f32(mf.taille, mb.taille, rng),
        }),
        (Some(mf), None) => Some(*mf),
        (None, Some(_)) | (None, None) => None,
    };

    // 3. Croisement NEAT des câbles (alignés par (source, cible))
    let mut cables_faible: BTreeMap<CleCable, &CableGene> = BTreeMap::new();
    for c in &faible.cables {
        cables_faible.insert(
            (CleNeurone::depuis(c.source), CleNeurone::depuis(c.cible)),
            c,
        );
    }

    let mut cables = Vec::with_capacity(fort.cables.len());
    let mut caches_utilises: BTreeSet<u32> = BTreeSet::new();
    let mut cles_vues: BTreeSet<CleCable> = BTreeSet::new();

    for c_fort in &fort.cables {
        let cle = (
            CleNeurone::depuis(c_fort.source),
            CleNeurone::depuis(c_fort.cible),
        );
        if !cles_vues.insert(cle) {
            continue;
        }
        // S'assurer que toute entrée d'œil référencée existe dans `paires_yeux`.
        if let RefNeurone::Entree { paire, .. } = c_fort.source
            && !ids_yeux.contains(&paire)
        {
            continue;
        }
        let choisi = if let Some(c_faible) = cables_faible.get(&cle) {
            if rng.random::<bool>() {
                **c_faible
            } else {
                *c_fort
            }
        } else {
            *c_fort
        };
        if let RefNeurone::Cache { id } = choisi.source {
            caches_utilises.insert(id);
        }
        if let RefNeurone::Cache { id } = choisi.cible {
            caches_utilises.insert(id);
        }
        cables.push(choisi);
    }

    // 4. Neurones cachés : on conserve ceux du parent fort (et on croise biais/tau
    //    lorsque le même ID existe chez le parent faible).
    let mut caches_faible: BTreeMap<u32, &NeuroneCache> = BTreeMap::new();
    for n in &faible.neurones_caches {
        caches_faible.insert(n.id, n);
    }
    let mut neurones_caches = Vec::with_capacity(fort.neurones_caches.len());
    let mut caches_presents: BTreeSet<u32> = BTreeSet::new();
    for n_fort in &fort.neurones_caches {
        // On garde tous les neurones cachés du parent fort (y compris ceux
        // temporairement déconnectés mais encore utiles en évolution) et ceux
        // référencés par les câbles retenus.
        let mut n = *n_fort;
        if let Some(n_faible) = caches_faible.get(&n.id) {
            n.biais = croiser_f32(n.biais, n_faible.biais, rng);
            n.tau = croiser_f32(n.tau, n_faible.tau, rng);
        }
        caches_presents.insert(n.id);
        neurones_caches.push(n);
    }
    // Sécurité : si un câble référençait un neurone caché absent (ne devrait pas arriver),
    // on le retire proprement.
    if !caches_utilises.is_subset(&caches_presents) {
        cables.retain(|c| {
            let ok_src = match c.source {
                RefNeurone::Cache { id } => caches_presents.contains(&id),
                _ => true,
            };
            let ok_dst = match c.cible {
                RefNeurone::Cache { id } => caches_presents.contains(&id),
                _ => true,
            };
            ok_src && ok_dst
        });
    }

    // 5. Morphologie 3D héritable
    let ma = &parent_a.morphologie;
    let mb = &parent_b.morphologie;
    let morphologie = Morphologie {
        personnalisee: ma.personnalisee || mb.personnalisee,
        paires_pattes: if rng.random::<bool>() {
            ma.paires_pattes
        } else {
            mb.paires_pattes
        },
        elancement: croiser_f32(ma.elancement, mb.elancement, rng).clamp(0.0, 1.0),
        longueur_cou: croiser_f32(ma.longueur_cou, mb.longueur_cou, rng).clamp(0.0, 1.0),
        longueur_queue: croiser_f32(ma.longueur_queue, mb.longueur_queue, rng).clamp(0.0, 1.0),
        segmentation: croiser_f32(ma.segmentation, mb.segmentation, rng).clamp(0.0, 1.0),
        type_bouche: if rng.random::<bool>() {
            ma.type_bouche
        } else {
            mb.type_bouche
        },
        teinte: croiser_f32(ma.teinte, mb.teinte, rng).clamp(0.0, 1.0),
        motif: if rng.random::<bool>() {
            ma.motif
        } else {
            mb.motif
        },
    };

    // 5 bis. Méta-plasticité locale V2.1 (étape 18a) : aucun tirage RNG si les
    //        deux parents sont V1 (vecteurs vides → empreintes 10a–17c intactes).
    let regles_plasticite =
        if parent_a.regles_plasticite.is_empty() && parent_b.regles_plasticite.is_empty() {
            Vec::new()
        } else {
            let cables_enfant: BTreeSet<(RefNeurone, RefNeurone)> =
                cables.iter().map(|c| (c.source, c.cible)).collect();
            let mut regles_faible: BTreeMap<(RefNeurone, RefNeurone), PlasticiteLocale> =
                BTreeMap::new();
            for r in &faible.regles_plasticite {
                regles_faible.insert((r.source, r.cible), r.plasticite);
            }
            let mut fusion: BTreeMap<(RefNeurone, RefNeurone), PlasticiteLocale> = BTreeMap::new();
            for r in &fort.regles_plasticite {
                let cle = (r.source, r.cible);
                if !cables_enfant.contains(&cle) {
                    continue;
                }
                let pl = if let Some(pb) = regles_faible.get(&cle) {
                    PlasticiteLocale {
                        eta: croiser_f32(r.plasticite.eta, pb.eta, rng).clamp(0.0, 1.0),
                        a: croiser_f32(r.plasticite.a, pb.a, rng).clamp(-1.0, 1.0),
                        b: croiser_f32(r.plasticite.b, pb.b, rng).clamp(-1.0, 1.0),
                        c: croiser_f32(r.plasticite.c, pb.c, rng).clamp(-1.0, 1.0),
                        d: croiser_f32(r.plasticite.d, pb.d, rng).clamp(-1.0, 1.0),
                        tau_eligibilite: croiser_f32(
                            r.plasticite.tau_eligibilite,
                            pb.tau_eligibilite,
                            rng,
                        )
                        .max(0.1),
                    }
                } else {
                    r.plasticite
                };
                if pl.est_active() {
                    fusion.insert(cle, pl);
                }
            }
            for r in &faible.regles_plasticite {
                let cle = (r.source, r.cible);
                if cables_enfant.contains(&cle)
                    && !fusion.contains_key(&cle)
                    && r.plasticite.est_active()
                    && rng.random::<bool>()
                {
                    fusion.insert(cle, r.plasticite);
                }
            }
            fusion
                .into_iter()
                .map(|((source, cible), plasticite)| ReglePlasticiteCable {
                    source,
                    cible,
                    plasticite,
                })
                .collect()
        };

    let modulateurs_internes =
        if parent_a.modulateurs_internes.is_empty() && parent_b.modulateurs_internes.is_empty() {
            Vec::new()
        } else {
            let mut mods: Vec<u32> = fort
                .modulateurs_internes
                .iter()
                .copied()
                .filter(|id| caches_presents.contains(id))
                .collect();
            for &id in &faible.modulateurs_internes {
                if mods.len() >= MODULATEURS_INTERNES_MAX {
                    break;
                }
                if caches_presents.contains(&id) && !mods.contains(&id) && rng.random::<bool>() {
                    mods.push(id);
                }
            }
            mods.sort_unstable();
            mods.dedup();
            mods.truncate(MODULATEURS_INTERNES_MAX);
            mods
        };

    // 6. Prochain identifiant libre > tous les IDs présents
    let mut max_id = paire_deplaceurs.id;
    for p in &paires_yeux {
        max_id = max_id.max(p.id);
    }
    for n in &neurones_caches {
        max_id = max_id.max(n.id);
    }
    let prochain_id = fort
        .prochain_id
        .max(faible.prochain_id)
        .max(max_id.saturating_add(1));

    Genome {
        version: fort.version,
        rayon: croiser_f32(parent_a.rayon, parent_b.rayon, rng),
        paires_yeux,
        paire_deplaceurs,
        biais_sorties: [
            croiser_f32(parent_a.biais_sorties[0], parent_b.biais_sorties[0], rng),
            croiser_f32(parent_a.biais_sorties[1], parent_b.biais_sorties[1], rng),
        ],
        neurones_caches,
        cables,
        prochain_id,
        machoire,
        regime: croiser_f32(parent_a.regime, parent_b.regime, rng).clamp(0.0, 1.0),
        vision_nocturne: croiser_f32(parent_a.vision_nocturne, parent_b.vision_nocturne, rng)
            .clamp(0.0, 1.0),
        plasticite_delta: croiser_f32(parent_a.plasticite_delta, parent_b.plasticite_delta, rng)
            .clamp(0.0, 1.0),
        carapace: croiser_f32(parent_a.carapace, parent_b.carapace, rng).clamp(0.0, 1.0),
        biais_cri: croiser_f32(parent_a.biais_cri, parent_b.biais_cri, rng).clamp(-4.0, 4.0),
        biais_niche: croiser_f32(parent_a.biais_niche, parent_b.biais_niche, rng).clamp(-4.0, 4.0),
        biais_signal_a: croiser_f32(parent_a.biais_signal_a, parent_b.biais_signal_a, rng)
            .clamp(-4.0, 4.0),
        biais_signal_b: croiser_f32(parent_a.biais_signal_b, parent_b.biais_signal_b, rng)
            .clamp(-4.0, 4.0),
        biais_outil: if parent_a.biais_outil == 0.0 && parent_b.biais_outil == 0.0 {
            0.0
        } else {
            croiser_f32(parent_a.biais_outil, parent_b.biais_outil, rng).clamp(-4.0, 4.0)
        },
        aquatique: croiser_f32(parent_a.aquatique, parent_b.aquatique, rng).clamp(0.0, 1.0),
        vol: croiser_f32(parent_a.vol, parent_b.vol, rng).clamp(0.0, 1.0),
        camouflage: croiser_f32(parent_a.camouflage, parent_b.camouflage, rng).clamp(0.0, 1.0),
        venin: croiser_f32(parent_a.venin, parent_b.venin, rng).clamp(0.0, 1.0),
        plasticite_hebb: croiser_f32(parent_a.plasticite_hebb, parent_b.plasticite_hebb, rng)
            .clamp(0.0, 1.0),
        memoire_sociale: if parent_a.memoire_sociale == 0.0 && parent_b.memoire_sociale == 0.0 {
            0.0
        } else {
            croiser_f32(parent_a.memoire_sociale, parent_b.memoire_sociale, rng).clamp(0.0, 1.0)
        },
        morphologie,
        regles_plasticite,
        modulateurs_internes,
        capacite_memoire_rapide: if parent_a.capacite_memoire_rapide == 0.0
            && parent_b.capacite_memoire_rapide == 0.0
        {
            0.0
        } else {
            croiser_f32(
                parent_a.capacite_memoire_rapide,
                parent_b.capacite_memoire_rapide,
                rng,
            )
            .clamp(0.0, 1.0)
        },
        biais_memoire_porte: if parent_a.biais_memoire_porte == 0.0
            && parent_b.biais_memoire_porte == 0.0
        {
            0.0
        } else {
            croiser_f32(
                parent_a.biais_memoire_porte,
                parent_b.biais_memoire_porte,
                rng,
            )
            .clamp(-4.0, 4.0)
        },
        biais_memoire_val0: if parent_a.biais_memoire_val0 == 0.0
            && parent_b.biais_memoire_val0 == 0.0
        {
            0.0
        } else {
            croiser_f32(
                parent_a.biais_memoire_val0,
                parent_b.biais_memoire_val0,
                rng,
            )
            .clamp(-4.0, 4.0)
        },
        biais_memoire_val1: if parent_a.biais_memoire_val1 == 0.0
            && parent_b.biais_memoire_val1 == 0.0
        {
            0.0
        } else {
            croiser_f32(
                parent_a.biais_memoire_val1,
                parent_b.biais_memoire_val1,
                rng,
            )
            .clamp(-4.0, 4.0)
        },
        biais_prehension: if parent_a.biais_prehension == 0.0 && parent_b.biais_prehension == 0.0 {
            0.0
        } else {
            croiser_f32(parent_a.biais_prehension, parent_b.biais_prehension, rng).clamp(-4.0, 4.0)
        },
        biais_impulsion: if parent_a.biais_impulsion == 0.0 && parent_b.biais_impulsion == 0.0 {
            0.0
        } else {
            croiser_f32(parent_a.biais_impulsion, parent_b.biais_impulsion, rng).clamp(-4.0, 4.0)
        },
        biais_liaison: if parent_a.biais_liaison == 0.0 && parent_b.biais_liaison == 0.0 {
            0.0
        } else {
            croiser_f32(parent_a.biais_liaison, parent_b.biais_liaison, rng).clamp(-4.0, 4.0)
        },
        biais_vocal: if parent_a.biais_vocal == [0.0; 3] && parent_b.biais_vocal == [0.0; 3] {
            [0.0; 3]
        } else {
            [
                croiser_f32(parent_a.biais_vocal[0], parent_b.biais_vocal[0], rng).clamp(-4.0, 4.0),
                croiser_f32(parent_a.biais_vocal[1], parent_b.biais_vocal[1], rng).clamp(-4.0, 4.0),
                croiser_f32(parent_a.biais_vocal[2], parent_b.biais_vocal[2], rng).clamp(-4.0, 4.0),
            ]
        },
        modules_caches: fort
            .modules_caches
            .iter()
            .copied()
            .filter(|(id, _)| caches_utilises.contains(id))
            .collect(),
        taux_mutation_modules: fort.taux_mutation_modules.clone(),
    }
}

/// Une espèce biologique active dans le monde (étape 10a).
#[derive(Debug, Clone)]
pub struct Espece {
    pub id: u32,
    pub representant: Genome,
    pub pas_creation: u64,
    pub effectif: u32,
}

/// Registre déterministe des espèces vivantes d'un `Monde`.
#[derive(Debug, Clone)]
pub struct RegistreEspeces {
    especes: Vec<Espece>,
    prochain_id: u32,
}

impl Default for RegistreEspeces {
    fn default() -> Self {
        Self {
            especes: Vec::new(),
            prochain_id: 1,
        }
    }
}

impl RegistreEspeces {
    /// Assigne un génome à l'espèce compatible la plus proche
    /// (`distance <= seuil_speciation`), ou fonde une nouvelle espèce si aucune
    /// ne correspond.
    pub fn assigner(&mut self, genome: &Genome, cfg: &ConfigReproduction, pas: u64) -> u32 {
        let mut meilleure: Option<(usize, f32)> = None;
        for (idx, esp) in self.especes.iter().enumerate() {
            let d = distance_genetique(genome, &esp.representant, cfg);
            if d <= cfg.seuil_speciation {
                match meilleure {
                    None => meilleure = Some((idx, d)),
                    Some((_, d_best)) if d < d_best => meilleure = Some((idx, d)),
                    _ => {}
                }
            }
        }
        if let Some((idx, _)) = meilleure {
            self.especes[idx].effectif = self.especes[idx].effectif.saturating_add(1);
            self.especes[idx].id
        } else {
            let id = self.prochain_id;
            self.prochain_id = self.prochain_id.saturating_add(1);
            self.especes.push(Espece {
                id,
                representant: genome.clone(),
                pas_creation: pas,
                effectif: 1,
            });
            id
        }
    }

    /// Recalcule les effectifs depuis les créatures vivantes et élague les
    /// espèces éteintes (sans jamais réutiliser leurs identifiants).
    pub fn synchroniser(&mut self, creatures: &[Creature]) {
        for esp in &mut self.especes {
            esp.effectif = 0;
        }
        for c in creatures {
            if c.espece_id == 0 || c.morte {
                continue;
            }
            if let Some(esp) = self.especes.iter_mut().find(|e| e.id == c.espece_id) {
                esp.effectif = esp.effectif.saturating_add(1);
            }
        }
        self.especes.retain(|e| e.effectif > 0);
    }

    /// Nombre d'espèces actuellement représentées par au moins un individu vivant.
    pub fn nombre_actives(&self) -> usize {
        self.especes.len()
    }

    /// Liste ordonnée des espèces actives (par `id` croissant).
    pub fn especes(&self) -> &[Espece] {
        &self.especes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigCreatures;
    use crate::genome::Cote;
    use crate::rng;

    #[test]
    fn distance_genetique_est_nulle_sur_soi_et_symetrique() {
        let cfg = ConfigReproduction::default();
        let mut r = rng::creer(1);
        let a = Genome::depart(&ConfigCreatures::default(), &mut r);
        let mut b = a.clone();
        b.rayon = 2.0;
        b.regime = 0.6;
        b.carapace = 0.4;

        assert_eq!(distance_genetique(&a, &a, &cfg), 0.0);
        let dab = distance_genetique(&a, &b, &cfg);
        let dba = distance_genetique(&b, &a, &cfg);
        assert!(dab > 0.0);
        assert!((dab - dba).abs() < 1e-6);
    }

    #[test]
    fn la_distance_separe_les_grandes_niches_ecologiques() {
        let cfg = ConfigReproduction::default();
        let mut r = rng::creer(2);
        let herb = Genome::depart(&ConfigCreatures::default(), &mut r);

        let mut carn = herb.clone();
        carn.regime = 1.0;
        carn.machoire = Some(Machoire { taille: 1.0 });

        let mut poisson = herb.clone();
        poisson.aquatique = 1.0;

        let mut oiseau = herb.clone();
        oiseau.vol = 1.0;

        assert!(
            distance_genetique(&herb, &carn, &cfg) > cfg.seuil_speciation,
            "herbivore et carnivore doivent être d'espèces distinctes"
        );
        assert!(
            distance_genetique(&herb, &poisson, &cfg) > cfg.seuil_speciation,
            "terrestre et poisson doivent être d'espèces distinctes"
        );
        assert!(
            distance_genetique(&herb, &oiseau, &cfg) > cfg.seuil_speciation,
            "terrestre et oiseau doivent être d'espèces distinctes"
        );
    }

    #[test]
    fn croisement_neat_produit_un_genome_valide_et_deterministe() {
        let cc = ConfigCreatures::default();
        let mut r = rng::creer(3);
        let mut a = Genome::depart(&cc, &mut r);
        let mut b = Genome::depart(&cc, &mut r);

        // Ajoute un neurone caché et deux câbles sur A.
        let id_cache = a.prochain_id;
        a.prochain_id += 1;
        a.neurones_caches.push(NeuroneCache {
            id: id_cache,
            biais: 0.25,
            tau: 0.2,
        });
        let src = RefNeurone::Entree {
            paire: a.paires_yeux[0].id,
            cote: Cote::Gauche,
            canal: 0,
        };
        let cache = RefNeurone::Cache { id: id_cache };
        let dst = RefNeurone::Sortie { cote: Cote::Droite };
        a.cables.push(CableGene {
            source: src,
            cible: cache,
            poids: 1.5,
            actif: true,
        });
        a.cables.push(CableGene {
            source: cache,
            cible: dst,
            poids: -0.8,
            actif: true,
        });

        // Modifie un poids et un trait écologique sur B.
        b.regime = 0.2;
        b.vision_nocturne = 0.6;
        if let Some(c) = b.cables.first_mut() {
            c.poids = 2.2;
        }

        let mut rng1 = rng::creer(12345);
        let mut rng2 = rng::creer(12345);
        let e1 = croiser_genomes(&a, &b, true, &mut rng1);
        let e2 = croiser_genomes(&a, &b, true, &mut rng2);
        assert_eq!(e1, e2, "le croisement NEAT doit être déterministe");
        assert!(
            e1.cerveau(1).is_ok(),
            "le génome croisé doit produire un cerveau valide"
        );
        assert!(
            e1.neurones_caches.iter().any(|n| n.id == id_cache),
            "l'innovation du parent le plus fort doit être héritée"
        );
    }

    #[test]
    fn registre_especes_separe_les_lignees_divergentes() {
        let cfg = ConfigReproduction::default();
        let mut reg = RegistreEspeces::default();
        let mut r = rng::creer(4);
        let herb = Genome::depart(&ConfigCreatures::default(), &mut r);
        let mut herb_proche = herb.clone();
        herb_proche.rayon += 0.05;
        let mut carn = herb.clone();
        carn.regime = 1.0;

        let id1 = reg.assigner(&herb, &cfg, 0);
        let id2 = reg.assigner(&herb_proche, &cfg, 10);
        let id3 = reg.assigner(&carn, &cfg, 20);

        assert_eq!(id1, 1);
        assert_eq!(id2, 1, "un individu proche rejoint la même espèce");
        assert_eq!(id3, 2, "un carnivore fonde une nouvelle espèce");
        assert_eq!(reg.nombre_actives(), 2);
    }
}
