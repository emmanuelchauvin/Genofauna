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
        ) {
            let p = match c.source {
                RefNeurone::Entree { .. } | RefNeurone::Interne { .. } => 1,
                RefNeurone::Cache { id } => prof_cache.get(&id).copied().unwrap_or(1) + 1,
                RefNeurone::Sortie { .. }
                | RefNeurone::Cri
                | RefNeurone::Niche
                | RefNeurone::SignalA
                | RefNeurone::SignalB => 1,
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
        if let crate::creature::Pilote::Cerveau(cerveau) = &c.pilote {
            somme_derive += f64::from(cerveau.derive_synaptique_moyenne());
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
}
