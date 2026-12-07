//! Mutations : le génome d'un petit est une copie de celui de son parent,
//! modifiée au hasard (Etape-5a §4).
//!
//! Toutes les mutations sont tentées à chaque naissance, chacune avec sa
//! probabilité (section `[evolution]`), dans cet **ordre fixe** :
//! 1. perturber les gènes du corps : le rayon ; l'angle, le demi-angle et
//!    la portée de chaque paire d'yeux ; la force des déplaceurs ;
//! 2. pour chaque câble : perturber son poids, puis le remplacer ;
//! 3. perturber le biais de chaque neurone (sorties, puis cachés) ;
//! 4. ajouter une paire d'yeux (s'il y en a moins de 3) ;
//! 5. retirer une paire d'yeux (s'il y en a plus d'une) ;
//! 6. ajouter un câble ;
//! 7. désactiver un câble ;
//! 8. insérer un neurone.
//!
//! Les valeurs d'abord, la structure ensuite : un câble ou un neurone qui
//! vient d'apparaître garde exactement ses valeurs de départ.
//!
//! Tous les tirages passent par le générateur donné : celui du petit,
//! `rng::deriver(graine, identifiant_du_petit)`. Le petit hérite donc d'un
//! génome déterministe. Chaque mutation garde le génome valide (bornes,
//! références, cerveau sans cycle).

use std::collections::{BTreeMap, BTreeSet};

use rand::RngExt;

use crate::config::ConfigEvolution;
use crate::genome::{
    ANGLE_OEIL_MAX, ANGLE_OEIL_MIN, CableGene, DEMI_ANGLE_MAX, DEMI_ANGLE_MIN, FORCE_MAX,
    FORCE_MIN, Genome, NeuroneCache, PAIRES_YEUX_MAX, PORTEE_MAX, PORTEE_MIN, PaireYeux, RAYON_MAX,
    RAYON_MIN, RefNeurone,
};
use crate::rng::{Generateur, gaussienne, tirer, uniforme};

/// Nombre d'essais pour trouver deux neurones à relier (mutation « ajouter
/// un câble ») : au-delà, la mutation est abandonnée.
pub const ESSAIS_AJOUT_CABLE: u32 = 20;

/// Applique les mutations au génome, dans l'ordre fixe décrit en tête du
/// module.
pub fn muter(genome: &mut Genome, e: &ConfigEvolution, g: &mut Generateur) {
    perturber_corps(genome, e, g);
    perturber_poids(genome, e, g);
    perturber_biais(genome, e, g);
    if genome.paires_yeux.len() < PAIRES_YEUX_MAX && tirer(g, e.proba_ajouter_yeux) {
        ajouter_paire_yeux(genome, g);
    }
    if genome.paires_yeux.len() > 1 && tirer(g, e.proba_retirer_yeux) {
        let rang = choisir(g, genome.paires_yeux.len());
        let id = genome.paires_yeux[rang].id;
        retirer_paire_yeux(genome, id);
    }
    if tirer(g, e.proba_ajouter_cable) {
        ajouter_cable(genome, e.poids_nouveau_cable_max, g);
    }
    if tirer(g, e.proba_desactiver_cable) {
        desactiver_cable(genome, g);
    }
    if tirer(g, e.proba_inserer_neurone) {
        inserer_neurone(genome, g);
    }
}

/// Un rang tiré uniformément dans `0..nombre` (`nombre > 0`). Le tirage se
/// fait sur 32 bits, pour ne pas dépendre de la taille de `usize`.
fn choisir(g: &mut Generateur, nombre: usize) -> usize {
    g.random_range(0..nombre as u32) as usize
}

/// 1. Chaque gène du corps, avec la probabilité `proba_perturber_corps`,
///    reçoit un bruit gaussien d'écart-type `ecart_type_corps × (max − min)`,
///    puis est ramené dans ses bornes.
fn perturber_corps(genome: &mut Genome, e: &ConfigEvolution, g: &mut Generateur) {
    let mut perturber = |valeur: &mut f32, min: f32, max: f32| {
        if tirer(g, e.proba_perturber_corps) {
            let bruit = gaussienne(g, e.ecart_type_corps * (max - min));
            *valeur = (*valeur + bruit).clamp(min, max);
        }
    };
    perturber(&mut genome.rayon, RAYON_MIN, RAYON_MAX);
    for paire in &mut genome.paires_yeux {
        perturber(&mut paire.angle, ANGLE_OEIL_MIN, ANGLE_OEIL_MAX);
        perturber(&mut paire.demi_angle, DEMI_ANGLE_MIN, DEMI_ANGLE_MAX);
        perturber(&mut paire.portee, PORTEE_MIN, PORTEE_MAX);
    }
    perturber(&mut genome.paire_deplaceurs.force, FORCE_MIN, FORCE_MAX);
}

/// 2. Pour chaque câble (actif ou non) : bruit gaussien sur le poids avec la
///    probabilité `proba_perturber_poids`, puis nouveau poids uniforme avec
///    la probabilité `proba_remplacer_poids`.
fn perturber_poids(genome: &mut Genome, e: &ConfigEvolution, g: &mut Generateur) {
    for cable in &mut genome.cables {
        if tirer(g, e.proba_perturber_poids) {
            cable.poids += gaussienne(g, e.ecart_type_poids);
        }
        if tirer(g, e.proba_remplacer_poids) {
            let max = e.poids_remplacement_max;
            cable.poids = uniforme(g, -max, max);
        }
    }
}

/// 3. Bruit gaussien sur le biais de chaque neurone (sorties, puis cachés),
///    avec la probabilité `proba_perturber_biais`.
fn perturber_biais(genome: &mut Genome, e: &ConfigEvolution, g: &mut Generateur) {
    let biais = genome
        .biais_sorties
        .iter_mut()
        .chain(genome.neurones_caches.iter_mut().map(|n| &mut n.biais));
    for b in biais {
        if tirer(g, e.proba_perturber_biais) {
            *b += gaussienne(g, e.ecart_type_biais);
        }
    }
}

/// 4. Nouvelle paire d'yeux, à la fin de la liste : angle, demi-angle et
///    portée tirés uniformément dans leurs bornes ; aucun câble.
pub fn ajouter_paire_yeux(genome: &mut Genome, g: &mut Generateur) {
    let id = genome.nouvel_identifiant();
    let angle = uniforme(g, ANGLE_OEIL_MIN, ANGLE_OEIL_MAX);
    let demi_angle = uniforme(g, DEMI_ANGLE_MIN, DEMI_ANGLE_MAX);
    let portee = uniforme(g, PORTEE_MIN, PORTEE_MAX);
    genome.paires_yeux.push(PaireYeux {
        id,
        angle,
        demi_angle,
        portee,
    });
}

/// 5. Retire la paire d'yeux `id` : ses neurones d'entrée disparaissent,
///    et avec eux les câbles qui en partent.
pub fn retirer_paire_yeux(genome: &mut Genome, id: u32) {
    genome.paires_yeux.retain(|p| p.id != id);
    genome
        .cables
        .retain(|c| !matches!(c.source, RefNeurone::Entree { paire, .. } if paire == id));
}

/// 6. Relie deux neurones qui ne l'étaient pas (dans aucun sens), sans
///    créer de cycle : source parmi les entrées et les cachés, cible parmi
///    les cachés et les sorties, poids uniforme dans
///    `[-poids_max, +poids_max]`. Jusqu'à `ESSAIS_AJOUT_CABLE` paires sont
///    tirées ; renvoie `false` si aucune ne convient.
pub fn ajouter_cable(genome: &mut Genome, poids_max: f32, g: &mut Generateur) -> bool {
    let caches = genome.caches();
    let mut sources = genome.entrees();
    sources.extend(&caches);
    let mut cibles = caches;
    cibles.extend(Genome::sorties());
    // Cibles de chaque neurone (tous câbles), pour la recherche de cycle.
    let mut suivants: BTreeMap<RefNeurone, Vec<RefNeurone>> = BTreeMap::new();
    let mut relies: BTreeSet<(RefNeurone, RefNeurone)> = BTreeSet::new();
    for c in &genome.cables {
        suivants.entry(c.source).or_default().push(c.cible);
        relies.insert((c.source, c.cible));
        relies.insert((c.cible, c.source));
    }
    for _ in 0..ESSAIS_AJOUT_CABLE {
        let source = sources[choisir(g, sources.len())];
        let cible = cibles[choisir(g, cibles.len())];
        if source == cible
            || relies.contains(&(source, cible))
            || chemin_existe(&suivants, cible, source)
        {
            continue;
        }
        let poids = uniforme(g, -poids_max, poids_max);
        genome.cables.push(CableGene {
            source,
            cible,
            poids,
            actif: true,
        });
        return true;
    }
    false
}

/// Vrai si l'on peut aller de `depart` à `arrivee` en suivant les câbles :
/// ajouter `arrivee → depart` fermerait alors une boucle.
fn chemin_existe(
    suivants: &BTreeMap<RefNeurone, Vec<RefNeurone>>,
    depart: RefNeurone,
    arrivee: RefNeurone,
) -> bool {
    let mut a_visiter = vec![depart];
    let mut vus = BTreeSet::new();
    while let Some(n) = a_visiter.pop() {
        if n == arrivee {
            return true;
        }
        if vus.insert(n)
            && let Some(cibles) = suivants.get(&n)
        {
            a_visiter.extend(cibles);
        }
    }
    false
}

/// Rangs des câbles actifs.
fn cables_actifs(genome: &Genome) -> Vec<usize> {
    (0..genome.cables.len())
        .filter(|&i| genome.cables[i].actif)
        .collect()
}

/// 7. Un câble actif, tiré au hasard, devient inactif. Renvoie `false` s'il
///    n'y a aucun câble actif.
pub fn desactiver_cable(genome: &mut Genome, g: &mut Generateur) -> bool {
    let actifs = cables_actifs(genome);
    if actifs.is_empty() {
        return false;
    }
    let i = actifs[choisir(g, actifs.len())];
    genome.cables[i].actif = false;
    true
}

/// 8. Un câble actif `a → b` de poids `w`, tiré au hasard, est désactivé ;
///    un neurone caché `n` (biais 0) apparaît, avec les câbles `a → n`
///    (poids 1) et `n → b` (poids `w`). Le comportement change peu : le
///    signal passe désormais par `tanh`. Renvoie `false` s'il n'y a aucun
///    câble actif.
pub fn inserer_neurone(genome: &mut Genome, g: &mut Generateur) -> bool {
    let actifs = cables_actifs(genome);
    if actifs.is_empty() {
        return false;
    }
    let i = actifs[choisir(g, actifs.len())];
    let ancien = genome.cables[i];
    genome.cables[i].actif = false;
    let id = genome.nouvel_identifiant();
    genome.neurones_caches.push(NeuroneCache { id, biais: 0.0 });
    let n = RefNeurone::Cache { id };
    genome.cables.push(CableGene {
        source: ancien.source,
        cible: n,
        poids: 1.0,
        actif: true,
    });
    genome.cables.push(CableGene {
        source: n,
        cible: ancien.cible,
        poids: ancien.poids,
        actif: true,
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigCreatures;
    use crate::genome::Cote;
    use crate::organes::TypeOrgane;
    use crate::perception::CANAUX;
    use crate::rng;

    /// Applique `nombre` mutations successives au génome de départ (graine
    /// `graine`) et vérifie le génome après **chacune** : bornes,
    /// références, cerveau sans cycle, entrées et sorties cohérentes avec
    /// le corps, cerveau évaluable. Renvoie le génome final et les nombres
    /// de paires d'yeux rencontrés.
    fn mutations_successives(graine: u64, nombre: u32) -> (Genome, BTreeSet<usize>) {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution::default();
        let mut g = rng::creer(graine);
        let mut genome = Genome::depart(&c, &mut g);
        let mut paires_vues = BTreeSet::new();
        for i in 0..nombre {
            muter(&mut genome, &e, &mut g);
            genome
                .valider()
                .unwrap_or_else(|erreur| panic!("après la mutation {i} : {erreur}"));
            paires_vues.insert(genome.paires_yeux.len());
            if i % 100 == 0 {
                let p = genome.phenotype(&c).unwrap();
                let entrees = p.plan.nombre(TypeOrgane::Oeil) * CANAUX.len();
                assert_eq!(p.cerveau.nombre_entrees, entrees);
                assert_eq!(
                    p.cerveau.nombre_sorties,
                    p.plan.nombre(TypeOrgane::Deplaceur)
                );
                let mut sorties = [0.0; 2];
                p.cerveau.evaluer(&vec![0.5; entrees], &mut sorties);
                assert!(sorties.iter().all(|s| (0.0..=1.0).contains(s)));
            }
        }
        (genome, paires_vues)
    }

    /// 10 000 mutations : 10 lignées de 1 000 mutations successives. Sans
    /// sélection, le génome grossit sans cesse ; une seule lignée de 10 000
    /// mutations (test ignoré ci-dessous) prend une dizaine de secondes en
    /// mode debug.
    #[test]
    fn dix_mille_mutations_gardent_le_genome_valide() {
        let mut paires_vues = BTreeSet::new();
        let (mut caches, mut inactifs) = (0, 0);
        for graine in 1..=10 {
            let (genome, paires) = mutations_successives(graine, 1000);
            paires_vues.extend(paires);
            caches += genome.neurones_caches.len();
            inactifs += genome.cables.iter().filter(|c| !c.actif).count();
        }
        // Toutes les sortes de mutations se sont produites.
        assert!(caches > 0, "aucun neurone inséré");
        assert!(inactifs > 0, "aucun câble désactivé");
        assert_eq!(
            paires_vues.len(),
            3,
            "nombres de paires vus : {paires_vues:?}"
        );
    }

    /// Une seule lignée de 10 000 mutations successives (long en debug :
    /// `cargo test -p genofauna-core --release -- --ignored dix_mille`).
    #[test]
    #[ignore]
    fn dix_mille_mutations_successives_sur_une_lignee() {
        let (genome, paires_vues) = mutations_successives(11, 10_000);
        assert!(!genome.neurones_caches.is_empty());
        assert_eq!(paires_vues.len(), 3);
    }

    #[test]
    fn la_mutation_est_deterministe() {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution::default();
        let muter_n_fois = |graine| {
            let mut g = rng::deriver(graine, 7);
            let mut genome = Genome::braitenberg(&c);
            for _ in 0..200 {
                muter(&mut genome, &e, &mut g);
            }
            genome
        };
        assert_eq!(muter_n_fois(1), muter_n_fois(1));
        assert_ne!(muter_n_fois(1), muter_n_fois(2));
    }

    #[test]
    fn inserer_un_neurone_change_peu_la_sortie() {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution::default();
        let mut g = rng::creer(12);
        let (mut proches, mut essais, mut ecart_total) = (0, 0, 0.0);
        for _ in 0..200 {
            // Un cerveau varié : Braitenberg, puis quelques mutations.
            let mut genome = Genome::braitenberg(&c);
            for _ in 0..30 {
                muter(&mut genome, &e, &mut g);
            }
            let avant = genome.cerveau().unwrap();
            if !inserer_neurone(&mut genome, &mut g) {
                continue; // plus aucun câble actif : rien à couper
            }
            genome.valider().unwrap();
            let apres = genome.cerveau().unwrap();
            for _ in 0..10 {
                let entrees: Vec<f32> = (0..avant.nombre_entrees).map(|_| g.random()).collect();
                let (mut s_avant, mut s_apres) = ([0.0; 2], [0.0; 2]);
                avant.evaluer(&entrees, &mut s_avant);
                apres.evaluer(&entrees, &mut s_apres);
                for k in 0..2 {
                    let ecart = (s_avant[k] - s_apres[k]).abs();
                    essais += 1;
                    ecart_total += ecart;
                    if ecart <= 0.25 {
                        proches += 1;
                    }
                }
            }
        }
        assert!(essais >= 2000, "trop peu d'essais : {essais}");
        let part = f64::from(proches) / f64::from(essais);
        let ecart_moyen = ecart_total / essais as f32;
        assert!(part >= 0.9, "{proches} sorties proches sur {essais}");
        assert!(ecart_moyen < 0.05, "écart moyen {ecart_moyen}");
    }

    #[test]
    fn inserer_un_neurone_coupe_le_cable_en_deux() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        genome.cables.truncate(1); // œil gauche → déplaceur droit, poids 1
        genome.cables[0].poids = 0.7;
        assert!(inserer_neurone(&mut genome, &mut rng::creer(1)));
        genome.valider().unwrap();
        assert_eq!(genome.neurones_caches.len(), 1);
        let n = RefNeurone::Cache {
            id: genome.neurones_caches[0].id,
        };
        assert!(!genome.cables[0].actif);
        assert_eq!(genome.cables[1].cible, n);
        assert_eq!(genome.cables[1].poids, 1.0);
        assert_eq!(genome.cables[2].source, n);
        assert_eq!(genome.cables[2].poids, 0.7);
        assert_eq!(
            genome.cables[2].cible,
            RefNeurone::Sortie { cote: Cote::Droite }
        );
        // Le signal passe par tanh : 0,3 + 0,7 × tanh(0,5).
        let mut sorties = [0.0; 2];
        genome.cerveau().unwrap().evaluer(&[0.5, 0.0], &mut sorties);
        assert_eq!(sorties[1], 0.3 + 0.7 * 0.5f32.tanh());
    }

    #[test]
    fn retirer_une_paire_d_yeux_emporte_ses_neurones_et_ses_cables() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c); // câbles depuis la paire 1
        ajouter_paire_yeux(&mut genome, &mut rng::creer(2));
        let nouvelle = genome.paires_yeux[1].id;
        genome.cables.push(CableGene {
            source: RefNeurone::Entree {
                paire: nouvelle,
                cote: Cote::Gauche,
                canal: 0,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 0.5,
            actif: true,
        });
        genome.valider().unwrap();
        assert_eq!(genome.nombre_entrees(), 4);

        retirer_paire_yeux(&mut genome, 1);
        genome.valider().unwrap();
        assert_eq!(genome.nombre_entrees(), 2);
        assert_eq!(
            genome.cables.len(),
            1,
            "les câbles de la paire 1 sont partis"
        );
        // Le câble restant part maintenant de l'entrée 0 (œil gauche de la
        // seule paire) ; le cerveau reste évaluable.
        let cerveau = genome.cerveau().unwrap();
        assert_eq!(cerveau.cables[0].source, 0);
        let mut sorties = [0.0; 2];
        cerveau.evaluer(&[1.0, 0.0], &mut sorties);
        assert_eq!(sorties, [0.8, 0.3]);
    }

    #[test]
    fn ajouter_un_cable_relie_deux_neurones_libres() {
        let c = ConfigCreatures::default();
        let mut g = rng::creer(3);
        let mut genome = Genome::depart(&c, &mut g);
        // Sans neurone caché : 2 entrées × 2 sorties = 4 câbles possibles.
        let mut appels = 0;
        while genome.cables.len() < 4 {
            ajouter_cable(&mut genome, 1.0, &mut g);
            appels += 1;
            assert!(appels < 20, "les 4 paires libres devraient être trouvées");
        }
        genome.valider().unwrap();
        assert!(genome.cables.iter().all(|c| c.poids.abs() <= 1.0));
        assert!(
            !ajouter_cable(&mut genome, 1.0, &mut g),
            "plus aucune paire libre"
        );
    }

    #[test]
    fn desactiver_un_cable() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        let mut g = rng::creer(4);
        assert!(desactiver_cable(&mut genome, &mut g));
        assert!(desactiver_cable(&mut genome, &mut g));
        assert!(genome.cables.iter().all(|c| !c.actif));
        assert!(
            !desactiver_cable(&mut genome, &mut g),
            "plus aucun câble actif"
        );
    }

    #[test]
    fn les_genes_du_corps_restent_dans_leurs_bornes() {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution {
            proba_perturber_corps: 1.0,
            ecart_type_corps: 2.0, // bruit énorme : les bornes sont atteintes
            ..ConfigEvolution::default()
        };
        let mut g = rng::creer(5);
        let mut genome = Genome::depart(&c, &mut g);
        let mut extremes = BTreeSet::new();
        for _ in 0..200 {
            muter(&mut genome, &e, &mut g);
            genome.valider().unwrap();
            if genome.rayon == RAYON_MIN || genome.rayon == RAYON_MAX {
                extremes.insert(genome.rayon.to_bits());
            }
        }
        assert_eq!(extremes.len(), 2, "rayon ramené aux deux bornes");
    }
}
