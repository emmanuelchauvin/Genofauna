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
use crate::genome::Classe;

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
    }

    let total_especes: u32 = especes.values().sum();
    MetriquesModes {
        nb_especes: especes.len() as u32,
        entropie_especes: entropie_shannon_bits(&especes, total_especes),
        nb_niches: niches.len() as u32,
        entropie_niches: entropie_shannon_bits(&niches, n),
        lignees_persistantes: lignees_ok.len() as u32,
        complexite_effective: (somme_complexite / f64::from(n)) as f32,
        diversite_morphologique: morphos.len() as u32,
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
    }
}
