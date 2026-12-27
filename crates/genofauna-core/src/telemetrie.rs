//! Télémétrie passive d'évolution ouverte inspirée de MODES (étape 10).
//!
//! 100 % en lecture seule : n'altère jamais la simulation ni les empreintes.
//! Mesure en continu :
//! - **Diversité écologique** : entropie de Shannon sur les espèces actives
//!   (`entropie_especes`) et sur les niches fonctionnelles discrétisées
//!   `régime × milieu × vol × nocturne` (`entropie_niches`) ;
//! - **Filtre de persistance** (`lignees_persistantes`) : nombre de lignées
//!   distinctes (fondateurs) dont au moins un descendant vivant a atteint
//!   `generation >= SEUIL_PERSISTANCE_GEN` ;
//! - **Complexité effective** (`complexite_effective`) : moyenne pondérée de la
//!   structure neuronale (câbles actifs + neurones cachés) par son coût
//!   métabolique réel, afin de distinguer la complexité utile du *bloat* ;
//! - **Diversité morphologique** (`diversite_morphologique`) : nombre de
//!   combinaisons morphologiques distinctes `(pattes, bouche, motif)` actives.

use std::collections::{BTreeMap, BTreeSet};

use crate::creature::Creature;
use crate::genome::{Classe, Genome, RefNeurone};
use crate::perception::Canal;

/// Seuil par défaut du filtre de persistance MODES (en générations).
pub const SEUIL_PERSISTANCE_GEN: u32 = 5;

/// Seuil par défaut de persistance (en nombre de relevés périodiques) pour
/// comptabiliser une composante dans la « nouvelle activité » de Bedau.
pub const SEUIL_ACTIVITE_BEDAU: u64 = 3;

/// Instantané des métriques d'activité évolutive de Bedau (*Bedau et al.,
/// 1998*), calculé en 100 % lecture seule (hors empreinte, zéro impact).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MetriquesBedau {
    /// Diversité `D(t)` : nombre de composantes évolutives (espèces actives, ou
    /// lignées fondatrices si la spéciation est inactive) vivantes à l'instant `t`.
    pub diversite: u32,
    /// Activité évolutive totale `A_tot(t) = Σ a_i(t)` cumulée sur les
    /// composantes vivantes à l'instant `t`.
    pub activite_totale: u64,
    /// Activité moyenne par composante vivante `A_moy(t) = A_tot(t) / D(t)`.
    pub activite_moyenne: f32,
    /// Nouvelle activité adaptative `A_nouv(t)` : nombre de composantes qui
    /// atteignent exactement le seuil de persistance (`seuil_nouveaute`) à ce
    /// relevé.
    pub nouvelle_activite: u32,
}

/// Suivi incrémental (en lecture seule) de l'activité évolutive de Bedau sur
/// une série de relevés périodiques.
#[derive(Debug, Clone)]
pub struct SuiviBedau {
    seuil_nouveaute: u64,
    activites: BTreeMap<u64, u64>,
}

impl Default for SuiviBedau {
    fn default() -> Self {
        Self::nouveau(SEUIL_ACTIVITE_BEDAU)
    }
}

impl SuiviBedau {
    /// Crée un suivi d'activité de Bedau avec le seuil de persistance donné
    /// (borné à `≥ 1`).
    pub fn nouveau(seuil_nouveaute: u64) -> Self {
        Self {
            seuil_nouveaute: seuil_nouveaute.max(1),
            activites: BTreeMap::new(),
        }
    }

    /// Enregistre un relevé de population vivante et renvoie les métriques de
    /// Bedau correspondantes (`D`, `A_tot`, `A_moy`, `A_nouv`).
    pub fn enregistrer(&mut self, creatures: &[Creature]) -> MetriquesBedau {
        let a_especes = creatures.iter().any(|c| !c.morte && c.espece_id > 0);
        let mut actives: BTreeSet<u64> = BTreeSet::new();
        for c in creatures {
            if c.morte {
                continue;
            }
            if a_especes {
                if c.espece_id > 0 {
                    actives.insert(u64::from(c.espece_id));
                }
            } else {
                actives.insert(c.fondateur);
            }
        }

        // Purge les composantes éteintes pour garder une mémoire O(D(t)).
        self.activites.retain(|id, _| actives.contains(id));

        let mut activite_totale = 0u64;
        let mut nouvelle_activite = 0u32;
        for id in &actives {
            let age = self.activites.entry(*id).or_insert(0);
            *age += 1;
            activite_totale += *age;
            if *age == self.seuil_nouveaute {
                nouvelle_activite += 1;
            }
        }

        let diversite = actives.len() as u32;
        let activite_moyenne = if diversite > 0 {
            (activite_totale as f64 / f64::from(diversite)) as f32
        } else {
            0.0
        };

        MetriquesBedau {
            diversite,
            activite_totale,
            activite_moyenne,
            nouvelle_activite,
        }
    }
}

/// Instantané des métriques MODES calculé en lecture seule sur une population.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MetriquesModes {
    /// Nombre d'espèces biologiques actives (`espece_id > 0`).
    pub nb_especes: u32,
    /// Entropie de Shannon (en bits) de la distribution des espèces vivantes.
    pub entropie_especes: f32,
    /// Nombre de niches fonctionnelles occupées (`régime × milieu × vol × nocturne`).
    pub nb_niches: u32,
    /// Entropie de Shannon (en bits) de la distribution des niches fonctionnelles.
    pub entropie_niches: f32,
    /// Nombre de lignées fondatrices persistantes (`generation >= seuil_gen`).
    pub lignees_persistantes: u32,
    /// Complexité cérébrale effective moyenne :
    /// `(cables_actifs + 2 * neurones_caches) * (1 + cout_cerveau)`.
    pub complexite_effective: f32,
    /// Nombre de morphologies distinctes `(paires_pattes, type_bouche, motif)` présentes.
    pub diversite_morphologique: u32,
    /// Nombre moyen de neurones cachés reliés à au moins un câble actif.
    pub neurones_caches_actifs_moy: f32,
    /// Profondeur moyenne du graphe neuronal actif (`0` sans câble, `1` réflexe
    /// direct `entrée → sortie`, `≥ 2` traitement via neurones cachés).
    pub profondeur_cerveau_moy: f32,
    /// Nombre moyen de facultés avancées actives combinées par créature
    /// (`0..=8` : CTRNN récurrent, DeltaNet, Social Cri/Allié, Camouflage,
    /// Venin, Spécialisation Vol/Aquatique, Construction de niche,
    /// Communication multi-canaux / Culture).
    pub facultes_actives_moy: f32,
    /// Valeur moyenne du gène `plasticite_hebb` (étape 11) chez les vivantes.
    pub plasticite_hebb_moy: f32,
    /// Dérive synaptique moyenne `|w(t) − w(0)|` mesurant l'apprentissage
    /// réel accumulé au cours de la vie sur les cerveaux CTRNN (étape 11).
    pub derive_synaptique_moy: f32,
    /// Pourcentage de créatures vivantes portant actuellement de la nourriture
    /// en poche (étape 12).
    pub pct_porteurs: f32,
    /// Pourcentage de créatures vivantes émettant activement `SignalA` (étape 13).
    pub pct_signal_a: f32,
    /// Pourcentage de créatures vivantes émettant activement `SignalB` (étape 13).
    pub pct_signal_b: f32,
    /// Part moyenne (%) de câbles actifs dotés d'une plasticité locale (V2.1 — étape 18a).
    pub pct_synapses_plastiques: f32,
    /// Constante de temps moyenne (s) des traces d'éligibilité actives (V2.1 — étape 18a).
    pub tau_eligibilite_moy: f32,
    /// Pourcentage de créatures vivantes possédant au moins 1 neurone caché
    /// neuromodulateur interne (V2.1 — étape 18a).
    pub pct_modulateurs_internes: f32,
    /// Valeur moyenne du gène `capacite_memoire_rapide` (V2.2 — étape 18b).
    pub capacite_memoire_rapide_moy: f32,
    /// Nombre moyen d'emplacements occupés dans `MemoireRapide` (V2.2 — étape 18b).
    pub slots_memoire_rapide_moy: f32,
}

fn entropie_shannon_bits(comptes: &BTreeMap<u32, u32>, total: u32) -> f32 {
    if total == 0 || comptes.len() <= 1 {
        return 0.0;
    }
    let inv_total = 1.0 / total as f64;
    let mut h = 0.0f64;
    for &c in comptes.values() {
        if c > 0 {
            let p = c as f64 * inv_total;
            h -= p * p.log2();
        }
    }
    h.max(0.0) as f32
}

/// Code discret de niche écologique dans `0..36` :
/// `classe (3) × milieu (3: terrestre/amphibie/aquatique) × vol (2) × nocturne (2)`.
fn code_niche(c: &Creature) -> u32 {
    let classe = match c.genome.classe() {
        Classe::Herbivore => 0u32,
        Classe::Omnivore => 1,
        Classe::Carnivore => 2,
    };
    let milieu = if c.genome.aquatique > 0.75 {
        2u32
    } else if c.genome.aquatique >= 0.25 {
        1
    } else {
        0
    };
    let volant = u32::from(c.genome.vol >= 0.30);
    let nocturne = u32::from(c.genome.vision_nocturne >= 0.50);
    ((classe * 3 + milieu) * 2 + volant) * 2 + nocturne
}

/// Calcule `(neurones_caches_actifs, profondeur_cerveau, facultes_actives)`
/// sur le génome d'une créature (100 % lecture seule, sûr face aux cycles CTRNN).
fn metriques_cerveau_genome(g: &Genome) -> (u32, u32, u32) {
    let mut caches_actifs: BTreeSet<u32> = BTreeSet::new();
    let mut a_cable_actif = false;
    let mut a_recurrent = false;
    let mut a_social = false;
    let mut a_niche = false;
    let mut a_culture = false;

    // Profondeur par relaxation bornée (tolère les cycles CTRNN sans boucle infinie).
    let canal_allie = Canal::Allie as u8;
    let mut prof_cache: BTreeMap<u32, u32> = BTreeMap::new();
    for c in &g.cables {
        if !c.actif {
            continue;
        }
        a_cable_actif = true;
        if let RefNeurone::Cache { id } = c.source {
            caches_actifs.insert(id);
        }
        if let RefNeurone::Cache { id } = c.cible {
            caches_actifs.insert(id);
        }
        if matches!(
            (c.source, c.cible),
            (RefNeurone::Cache { .. }, RefNeurone::Cache { .. })
        ) {
            a_recurrent = true;
        }
        if matches!(c.cible, RefNeurone::Cri)
            || matches!(
                c.source,
                RefNeurone::Entree { canal, .. } if canal == canal_allie
            )
        {
            a_social = true;
        }
        if matches!(c.cible, RefNeurone::Niche)
            || matches!(
                c.source,
                RefNeurone::Interne { etat }
                    if matches!(
                        etat,
                        crate::genome::EtatInterne::Transport
                            | crate::genome::EtatInterne::AbriNid
                            | crate::genome::EtatInterne::CapNid
                    )
            )
        {
            a_niche = true;
        }
        if matches!(c.cible, RefNeurone::SignalA | RefNeurone::SignalB)
            || matches!(
                c.source,
                RefNeurone::Interne { etat }
                    if matches!(
                        etat,
                        crate::genome::EtatInterne::EcouteA
                            | crate::genome::EtatInterne::EcouteB
                            | crate::genome::EtatInterne::CapSignal
                            | crate::genome::EtatInterne::EcouteAGauche
                            | crate::genome::EtatInterne::EcouteADroite
                            | crate::genome::EtatInterne::EcouteBGauche
                            | crate::genome::EtatInterne::EcouteBDroite
                    )
            )
        {
            a_culture = true;
        }
        if matches!(
            c.source,
            RefNeurone::Entree { .. } | RefNeurone::Interne { .. }
        ) && let RefNeurone::Cache { id } = c.cible
        {
            prof_cache.entry(id).or_insert(1);
        }
    }

    let max_passes = caches_actifs.len().min(8);
    for _ in 0..max_passes {
        let mut change = false;
        for c in &g.cables {
            if !c.actif {
                continue;
            }
            if let (RefNeurone::Cache { id: src }, RefNeurone::Cache { id: dst }) =
                (c.source, c.cible)
                && src != dst
                && let Some(&p_src) = prof_cache.get(&src)
            {
                let cand = (p_src + 1).min(max_passes as u32 + 1);
                let cur = prof_cache.get(&dst).copied().unwrap_or(0);
                if cand > cur {
                    prof_cache.insert(dst, cand);
                    change = true;
                }
            }
        }
        if !change {
            break;
        }
    }

    let mut profondeur = u32::from(a_cable_actif);
    for c in &g.cables {
        if !c.actif {
            continue;
        }
        if matches!(
            c.cible,
            RefNeurone::Sortie { .. }
                | RefNeurone::Cri
                | RefNeurone::Niche
                | RefNeurone::SignalA
                | RefNeurone::SignalB
                | RefNeurone::ActionOutil
                | RefNeurone::MemoirePorte
                | RefNeurone::MemoireValEcrire0
                | RefNeurone::MemoireValEcrire1
                | RefNeurone::Prehension
                | RefNeurone::Impulsion
                | RefNeurone::Liaison
                | RefNeurone::VocalBande0
                | RefNeurone::VocalBande1
                | RefNeurone::VocalBande2
        ) {
            let p = match c.source {
                RefNeurone::Entree { .. } | RefNeurone::Interne { .. } => 1,
                RefNeurone::Cache { id } => prof_cache.get(&id).copied().unwrap_or(1) + 1,
                RefNeurone::Sortie { .. }
                | RefNeurone::Cri
                | RefNeurone::Niche
                | RefNeurone::SignalA
                | RefNeurone::SignalB
                | RefNeurone::ActionOutil
                | RefNeurone::MemoirePorte
                | RefNeurone::MemoireValEcrire0
                | RefNeurone::MemoireValEcrire1
                | RefNeurone::Prehension
                | RefNeurone::Impulsion
                | RefNeurone::Liaison
                | RefNeurone::VocalBande0
                | RefNeurone::VocalBande1
                | RefNeurone::VocalBande2 => 1,
            };
            if p > profondeur {
                profondeur = p;
            }
        }
    }

    let facultes = u32::from(a_recurrent)
        + u32::from(g.plasticite_delta >= 0.30)
        + u32::from(a_social)
        + u32::from(g.camouflage >= 0.30)
        + u32::from(g.venin >= 0.30)
        + u32::from(g.vol >= 0.30 || g.aquatique >= 0.50)
        + u32::from(a_niche)
        + u32::from(a_culture);

    (caches_actifs.len() as u32, profondeur, facultes)
}

/// Calcule les métriques MODES en lecture seule sur `creatures`.
pub fn calculer_modes(creatures: &[Creature], seuil_persistance_gen: u32) -> MetriquesModes {
    let n = creatures.len() as u32;
    if n == 0 {
        return MetriquesModes::default();
    }

    let mut especes: BTreeMap<u32, u32> = BTreeMap::new();
    let mut niches: BTreeMap<u32, u32> = BTreeMap::new();
    let mut lignees_ok: BTreeSet<u64> = BTreeSet::new();
    let mut morphos: BTreeSet<(u8, u8, u8)> = BTreeSet::new();
    let mut somme_complexite = 0.0f64;
    let mut somme_caches_actifs = 0.0f64;
    let mut somme_profondeur = 0.0f64;
    let mut somme_facultes = 0.0f64;
    let mut somme_hebb = 0.0f64;
    let mut somme_derive = 0.0f64;
    let mut somme_pct_plast = 0.0f64;
    let mut somme_tau_e = 0.0f64;
    let mut nb_avec_tau_e = 0u32;
    let mut nb_avec_mod_int = 0u32;
    let mut somme_cap_mem_rap = 0.0f64;
    let mut somme_slots_mem_rap = 0.0f64;
    let mut nb_porteurs = 0u32;
    let mut nb_signal_a = 0u32;
    let mut nb_signal_b = 0u32;

    for c in creatures {
        if c.morte {
            continue;
        }
        if c.espece_id > 0 {
            *especes.entry(c.espece_id).or_insert(0) += 1;
        }
        *niches.entry(code_niche(c)).or_insert(0) += 1;
        if c.generation >= seuil_persistance_gen {
            lignees_ok.insert(c.fondateur);
        }
        let m = c
            .genome
            .morphologie
            .resolue(c.fondateur, c.ilot_origine, &c.genome);
        morphos.insert((m.paires_pattes, m.type_bouche, m.motif));

        let cables = c.genome.nombre_cables_actifs() as f64;
        let caches = c.genome.neurones_caches.len() as f64;
        let poids_cout = 1.0 + f64::from(c.cout_cerveau.max(0.0));
        somme_complexite += (cables + 2.0 * caches) * poids_cout;

        let (ca, prof, fac) = metriques_cerveau_genome(&c.genome);
        somme_caches_actifs += f64::from(ca);
        somme_profondeur += f64::from(prof);
        somme_facultes += f64::from(fac);
        somme_hebb += f64::from(c.genome.plasticite_hebb);
        somme_cap_mem_rap += f64::from(c.genome.capacite_memoire_rapide);
        if let Some(mr) = c.memoire_rapide.as_deref() {
            somme_slots_mem_rap += mr.nombre_occupes() as f64;
        }
        if let crate::creature::Pilote::Cerveau(cerveau) = &c.pilote {
            somme_derive += f64::from(cerveau.derive_synaptique_moyenne());
            let nb_liens = cerveau.liens_actifs().len();
            let nb_plast = cerveau.nombre_synapses_plastiques();
            if nb_liens > 0 && nb_plast > 0 {
                somme_pct_plast += 100.0 * (nb_plast as f64) / (nb_liens as f64);
                somme_tau_e += f64::from(cerveau.tau_eligibilite_moyen());
                nb_avec_tau_e += 1;
            }
            if cerveau.nombre_modulateurs_internes() > 0 {
                nb_avec_mod_int += 1;
            }
        }
        if c.energie_transportee > crate::energie::Energie::ZERO {
            nb_porteurs += 1;
        }
        if c.signal_a >= crate::culture::SEUIL_SIGNAL_VOCAL {
            nb_signal_a += 1;
        }
        if c.signal_b >= crate::culture::SEUIL_SIGNAL_VOCAL {
            nb_signal_b += 1;
        }
    }

    let total_especes: u32 = especes.values().sum();
    let inv_n = 1.0 / f64::from(n);
    MetriquesModes {
        nb_especes: especes.len() as u32,
        entropie_especes: entropie_shannon_bits(&especes, total_especes),
        nb_niches: niches.len() as u32,
        entropie_niches: entropie_shannon_bits(&niches, n),
        lignees_persistantes: lignees_ok.len() as u32,
        complexite_effective: (somme_complexite * inv_n) as f32,
        diversite_morphologique: morphos.len() as u32,
        neurones_caches_actifs_moy: (somme_caches_actifs * inv_n) as f32,
        profondeur_cerveau_moy: (somme_profondeur * inv_n) as f32,
        facultes_actives_moy: (somme_facultes * inv_n) as f32,
        plasticite_hebb_moy: (somme_hebb * inv_n) as f32,
        derive_synaptique_moy: (somme_derive * inv_n) as f32,
        pct_porteurs: (100.0 * f64::from(nb_porteurs) * inv_n) as f32,
        pct_signal_a: (100.0 * f64::from(nb_signal_a) * inv_n) as f32,
        pct_signal_b: (100.0 * f64::from(nb_signal_b) * inv_n) as f32,
        pct_synapses_plastiques: (somme_pct_plast * inv_n) as f32,
        tau_eligibilite_moy: if nb_avec_tau_e > 0 {
            (somme_tau_e / f64::from(nb_avec_tau_e)) as f32
        } else {
            0.0
        },
        pct_modulateurs_internes: (100.0 * f64::from(nb_avec_mod_int) * inv_n) as f32,
        capacite_memoire_rapide_moy: (somme_cap_mem_rap * inv_n) as f32,
        slots_memoire_rapide_moy: (somme_slots_mem_rap * inv_n) as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigMonde;
    use crate::genome::Genome;
    use crate::monde::Monde;

    #[test]
    fn modes_mesure_entropie_niches_et_persistance() {
        let mut c = ConfigMonde::default();
        c.predation.actif = true;
        c.reproduction.actif = true;

        let g_herb = Genome::immobile(&c.creatures);
        let mut g_carn = g_herb.clone();
        g_carn.regime = 1.0;
        g_carn.machoire = Some(crate::genome::Machoire { taille: 1.0 });

        let (mut m, _) = Monde::nouveau_avec_population(c, vec![(g_herb, 4), (g_carn, 4)]).unwrap();
        // Simule 2 lignées persistantes (génération >= 5).
        m.creatures_mut_test()[0].generation = 6;
        m.creatures_mut_test()[4].generation = 8;

        let met = calculer_modes(m.creatures(), SEUIL_PERSISTANCE_GEN);
        assert_eq!(met.nb_especes, 2);
        assert!(
            (met.entropie_especes - 1.0).abs() < 1e-4,
            "2 espèces 50/50 → 1,0 bit d'entropie"
        );
        assert_eq!(met.nb_niches, 2);
        assert!((met.entropie_niches - 1.0).abs() < 1e-4);
        assert_eq!(met.lignees_persistantes, 2);
        assert_eq!(met.neurones_caches_actifs_moy, 0.0);
        assert_eq!(met.profondeur_cerveau_moy, 0.0);
    }

    #[test]
    fn thermometre_cerveau_mesure_profondeur_caches_et_facultes() {
        use crate::genome::{CableGene, Cote, NeuroneCache};

        let c = ConfigMonde::default();
        let mut g = Genome::immobile(&c.creatures);
        g.neurones_caches.push(NeuroneCache {
            id: 1,
            biais: 0.0,
            tau: 1.0,
        });
        g.neurones_caches.push(NeuroneCache {
            id: 2,
            biais: 0.0,
            tau: 2.0,
        });
        // Chaîne entrée -> caché 1 -> caché 2 -> sortie (profondeur 3) + boucle CTRNN.
        g.cables.push(CableGene {
            source: RefNeurone::Entree {
                paire: 0,
                cote: Cote::Gauche,
                canal: Canal::Nourriture as u8,
            },
            cible: RefNeurone::Cache { id: 1 },
            poids: 1.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Cache { id: 1 },
            cible: RefNeurone::Cache { id: 2 },
            poids: 1.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Cache { id: 2 },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Cache { id: 2 },
            cible: RefNeurone::Cri,
            poids: 0.5,
            actif: true,
        });
        g.plasticite_delta = 0.8;
        g.camouflage = 0.5;
        g.venin = 0.4;
        g.vol = 0.6;

        let (caches, prof, fac) = metriques_cerveau_genome(&g);
        assert_eq!(caches, 2);
        assert_eq!(prof, 3);
        assert_eq!(fac, 6);
    }

    #[test]
    fn suivi_bedau_mesure_activite_totale_moyenne_et_nouvelle_activite() {
        let mut c = ConfigMonde::default();
        c.predation.actif = true;
        c.reproduction.actif = true;

        let g_herb = Genome::immobile(&c.creatures);
        let mut g_carn = g_herb.clone();
        g_carn.regime = 1.0;
        g_carn.machoire = Some(crate::genome::Machoire { taille: 1.0 });

        let (m, _) = Monde::nouveau_avec_population(c, vec![(g_herb, 2), (g_carn, 2)]).unwrap();
        let mut suivi = SuiviBedau::nouveau(3);

        let b1 = suivi.enregistrer(m.creatures());
        assert_eq!(b1.diversite, 2);
        assert_eq!(b1.activite_totale, 2);
        assert!((b1.activite_moyenne - 1.0).abs() < 1e-5);
        assert_eq!(b1.nouvelle_activite, 0);

        let b2 = suivi.enregistrer(m.creatures());
        assert_eq!(b2.activite_totale, 4);
        assert_eq!(b2.nouvelle_activite, 0);

        // Au 3e relevé, les 2 espèces franchissent le seuil adaptatif (3).
        let b3 = suivi.enregistrer(m.creatures());
        assert_eq!(b3.activite_totale, 6);
        assert!((b3.activite_moyenne - 3.0).abs() < 1e-5);
        assert_eq!(b3.nouvelle_activite, 2);

        // Au 4e relevé, elles continuent de cumuler mais ne sont plus « nouvelles ».
        let b4 = suivi.enregistrer(m.creatures());
        assert_eq!(b4.activite_totale, 8);
        assert_eq!(b4.nouvelle_activite, 0);
    }
}
