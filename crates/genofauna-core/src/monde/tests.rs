//! Tests unitaires du module `monde`.

use super::*;

fn monde(config: ConfigMonde) -> Monde {
    Monde::nouveau(config).expect("configuration valide")
}

#[test]
fn un_monde_neuf_n_a_fait_aucun_pas() {
    assert_eq!(monde(ConfigMonde::default()).nombre_de_pas(), 0);
}

#[test]
fn mille_pas_donnent_mille() {
    let mut m = monde(ConfigMonde::default());
    for _ in 0..1000 {
        m.pas();
    }
    assert_eq!(m.nombre_de_pas(), 1000);
}

#[test]
fn une_configuration_invalide_est_refusee() {
    let config = ConfigMonde {
        largeur: -1.0,
        ..ConfigMonde::default()
    };
    assert!(Monde::nouveau(config).is_err());
}

#[test]
fn le_demarrage_pose_les_granules_initiales_dans_la_limite_du_budget() {
    let m = monde(ConfigMonde::default());
    assert_eq!(m.granules().len(), 200);
    assert_eq!(m.statistiques().energie_granules, 2000.0);
    assert_eq!(m.reservoir(), Energie::depuis_unites(8000.0));

    // Budget de 55 : seulement 5 granules de 10.
    let m = monde(ConfigMonde {
        energie_totale_max: 55.0,
        ..ConfigMonde::default()
    });
    assert_eq!(m.granules().len(), 5);
}

#[test]
fn les_identifiants_commencent_a_un_et_croissent() {
    let m = monde(ConfigMonde {
        granules_initiales: 3,
        billes_essai: 2,
        ..ConfigMonde::default()
    });
    let ids: Vec<_> = m
        .granules()
        .iter()
        .map(|g| g.id)
        .chain(m.billes().iter().map(|b| b.id))
        .collect();
    assert_eq!(ids, vec![1, 2, 3, 4, 5]);
}

#[test]
fn les_granules_ne_se_chevauchent_pas_et_restent_loin_des_murs() {
    let mut m = monde(ConfigMonde::default());
    for _ in 0..3000 {
        m.pas();
    }
    let r = m.config().rayon_granule;
    let granules = m.granules();
    assert!(granules.len() > 200);
    for (i, a) in granules.iter().enumerate() {
        assert!(a.position.x >= r && a.position.x <= m.config().largeur - r);
        assert!(a.position.y >= r && a.position.y <= m.config().hauteur - r);
        for b in &granules[i + 1..] {
            assert!((a.position - b.position).norme() > 2.0 * r);
        }
    }
}

#[test]
fn l_energie_des_granules_ne_depasse_jamais_le_budget() {
    // Avec la configuration par défaut, le réservoir est vidé vers 160 s
    // simulées : les 100 000 pas couvrent largement ce régime.
    let mut m = monde(ConfigMonde::default());
    let max = Energie::depuis_unites(m.config().energie_totale_max);
    let par_granule = Energie::depuis_unites(m.config().energie_par_granule);
    let mut budget_atteint = false;
    for _ in 0..100_000 {
        m.pas();
        let reelle: Energie = m.granules().iter().map(|g| g.energie).sum();
        assert!(reelle <= max, "énergie {reelle} > budget {max}");
        assert_eq!(
            reelle.en_unites(),
            m.statistiques().energie_granules,
            "total tenu à jour"
        );
        assert!(m.reservoir() >= Energie::ZERO);
        // Conservation exacte, au millième près.
        assert_eq!(m.energie_totale_exacte(), max);
        budget_atteint |= m.reservoir() < par_granule;
    }
    assert!(budget_atteint, "le test doit couvrir le budget plein");
}

#[test]
fn repousse_d_environ_150_granules_en_30_secondes() {
    let mut m = monde(ConfigMonde {
        granules_initiales: 0,
        debit_nourriture: 5.0,
        ..ConfigMonde::default()
    });
    for _ in 0..900 {
        m.pas(); // 900 pas × 1/30 s = 30 s
    }
    let n = m.granules().len();
    assert!((145..=155).contains(&n), "{n} granules après 30 s");
}

#[test]
fn budget_plein_pas_de_rafale_ensuite() {
    // Budget de 3 granules, déjà posées : la repousse est bloquée pendant
    // 10 s, ce qui sans plafond accumulerait 50 granules en attente.
    let mut m = monde(ConfigMonde {
        energie_totale_max: 30.0,
        granules_initiales: 3,
        debit_nourriture: 5.0, // 1/6 de granule par pas
        ..ConfigMonde::default()
    });
    for _ in 0..300 {
        m.pas();
    }
    assert_eq!(m.granules().len(), 3);
    // On libère de la place pour deux granules : une seule renaît
    // aussitôt (l'accumulateur était plafonné à 1), la seconde attend
    // le débit normal (environ 6 pas).
    let ids: Vec<_> = m.granules().iter().take(2).map(|g| g.id).collect();
    for id in ids {
        m.retirer_granule(id);
    }
    m.pas();
    assert_eq!(m.granules().len(), 2);
    for _ in 0..4 {
        m.pas();
    }
    assert_eq!(m.granules().len(), 2, "pas de rafale");
    for _ in 0..5 {
        m.pas();
    }
    assert_eq!(m.granules().len(), 3);
}

#[test]
fn retirer_granule_rend_l_energie_et_vide_la_grille() {
    let mut m = monde(ConfigMonde::default());
    let granule = m.granules()[10].clone();
    let avant = m.statistiques();
    assert!(
        m.granules_proches(granule.position, 0.0)
            .contains(&granule.id)
    );

    assert_eq!(m.retirer_granule(granule.id), Some(granule.energie));

    let apres = m.statistiques();
    assert_eq!(apres.nombre_granules, avant.nombre_granules - 1);
    assert_eq!(
        apres.reservoir,
        avant.reservoir + granule.energie.en_unites()
    );
    assert!(
        !m.granules_proches(granule.position, 0.0)
            .contains(&granule.id)
    );
    assert!(m.granules().iter().all(|g| g.id != granule.id));
    assert_eq!(m.retirer_granule(granule.id), None, "déjà retirée");
}

#[test]
fn retraits_groupes_un_seul_compactage_garde_l_ordre() {
    let mut m = monde(ConfigMonde::default());
    let n = m.granules().len();
    let cibles: Vec<_> = [3, 7, 11]
        .iter()
        .map(|&r| m.granules()[r].clone())
        .collect();
    let total = m.energie_totale_exacte();

    // Pendant le pas : marquées, sorties de la grille, mais encore dans le Vec.
    for g in &cibles {
        let rang = m.rang_granule(g.id).unwrap();
        let energie = m.marquer_granule_retiree(rang);
        m.reservoir += energie;
        assert!(!m.granules_proches(g.position, 0.0).contains(&g.id));
        assert_eq!(m.rang_granule(g.id), None, "plus visible");
    }
    assert_eq!(m.granules().len(), n);
    assert_eq!(m.energie_totale_exacte(), total, "énergie conservée");

    // Fin de pas : une seule passe.
    m.compacter();
    assert_eq!(m.granules().len(), n - 3);
    assert!(m.granules().windows(2).all(|w| w[0].id < w[1].id));
    for g in &cibles {
        assert!(m.granules().iter().all(|x| x.id != g.id));
    }
    assert_eq!(m.energie_totale_exacte(), total);
}

#[test]
fn les_billes_bougent_restent_dans_le_monde_et_ne_se_chevauchent_presque_pas() {
    let mut m = monde(ConfigMonde {
        billes_essai: 200,
        largeur: 60.0,
        hauteur: 60.0,
        ..ConfigMonde::default()
    });
    let depart: Vec<Vec2> = m.billes().iter().map(|b| b.corps.position).collect();
    for _ in 0..600 {
        m.pas();
    }
    let billes = m.billes();
    let ont_bouge = billes
        .iter()
        .zip(&depart)
        .filter(|(b, p)| (b.corps.position - **p).norme() > 0.5)
        .count();
    assert!(ont_bouge > 150, "seulement {ont_bouge} billes ont bougé");
    assert!(m.statistiques().energie_cinetique_billes > 0.0);
    for (i, a) in billes.iter().enumerate() {
        let p = a.corps.position;
        // Les collisions (étape 6) peuvent pousser une bille un peu
        // au-delà d'un mur ; elle est replacée au pas suivant.
        assert!(p.x > -0.5 && p.x < 60.5 && p.y > -0.5 && p.y < 60.5);
        for b in &billes[i + 1..] {
            let d = (a.corps.position - b.corps.position).norme();
            assert!(
                d > 1.5,
                "chevauchement important entre {} et {}",
                a.id,
                b.id
            );
        }
    }
}

#[test]
fn meme_graine_meme_empreinte_graines_differentes_empreintes_differentes() {
    let config = ConfigMonde {
        billes_essai: 200,
        ..ConfigMonde::default()
    };
    let mut a = monde(config.clone());
    let mut b = monde(config.clone());
    let mut c = monde(ConfigMonde {
        graine: 43,
        ..config
    });
    for _ in 0..10_000 {
        a.pas();
        b.pas();
        c.pas();
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert_ne!(a.empreinte(), c.empreinte());
}

#[test]
fn l_empreinte_change_quand_l_etat_change() {
    let mut m = monde(ConfigMonde::default());
    let e0 = m.empreinte();
    m.pas();
    assert_ne!(m.empreinte(), e0);
    let e1 = m.empreinte();
    let id = m.granules()[0].id;
    m.retirer_granule(id);
    assert_ne!(m.empreinte(), e1);
}

// --- Étape 3 : créatures ---------------------------------------------

use crate::bilan::BilanFinal;
use crate::cerveau::Cerveau;
use crate::config::{ConfigCreatures, ConfigPredation};
use crate::obstacles::Fourre;
use std::f32::consts::PI;

/// Monde sans nourriture ni repousse, pour poser les choses à la main.
fn monde_vide() -> Monde {
    monde(ConfigMonde {
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    })
}

fn poser_creature(
    m: &mut Monde,
    position: Vec2,
    orientation: f32,
    cerveau: TypeCerveau,
) -> Identifiant {
    let genome = Genome::pour_type(cerveau, &m.config.creatures);
    assert!(m.ajouter_creature(
        position,
        orientation,
        genome,
        cerveau == TypeCerveau::Hasard,
        OrigineCreature::Depart
    ));
    m.creatures.last().unwrap().id
}

/// Pose une granule en prenant son énergie dans le réservoir.
fn poser_granule(m: &mut Monde, position: Vec2) -> Identifiant {
    m.reservoir -= m.energie_par_granule;
    m.creer_granule(position, OrigineGranule::Depart);
    m.granules.last().unwrap().id
}

fn creature(m: &Monde, id: Identifiant) -> &Creature {
    m.creatures
        .iter()
        .find(|c| c.id == id)
        .expect("créature vivante")
}

/// Remplace le cerveau d'une créature par des commandes constantes.
fn commandes_constantes(m: &mut Monde, id: Identifiant, gauche: f32, droite: f32) {
    let mut cerveau = Cerveau::vide(2, 2);
    cerveau.biais = vec![gauche, droite];
    let c = m.creatures.iter_mut().find(|c| c.id == id).unwrap();
    c.pilote = Pilote::Cerveau(cerveau);
}

fn config_creatures(nombre: u32, cerveau: TypeCerveau) -> ConfigMonde {
    ConfigMonde {
        energie_totale_max: 3000.0,
        debit_nourriture: 1.0,
        granules_initiales: 50,
        creatures: ConfigCreatures {
            nombre,
            cerveau,
            ..ConfigCreatures::default()
        },
        ..ConfigMonde::default()
    }
}

#[test]
fn au_demarrage_les_creatures_prennent_leur_energie_dans_le_reservoir() {
    let m = monde(config_creatures(20, TypeCerveau::Braitenberg));
    assert_eq!(m.creatures().len(), 20);
    // Créatures d'abord (ids 1 à 20), puis les granules.
    assert_eq!(m.creatures()[0].id, 1);
    assert_eq!(m.granules()[0].id, 21);
    // 3 000 − 20 × (50 + 20) − 50 × 10 = 1 100.
    assert_eq!(m.reservoir(), Energie::depuis_unites(1100.0));
    assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(3000.0));

    // Réservoir trop petit : seulement 2 créatures de 70.
    let m = monde(ConfigMonde {
        energie_totale_max: 150.0,
        ..config_creatures(5, TypeCerveau::Braitenberg)
    });
    assert_eq!(m.creatures().len(), 2);
}

#[test]
fn invariant_exact_a_chaque_pas_avec_morts_et_carcasses() {
    // Version courte (20 000 pas, billes comprises) ; la version longue
    // sur config/comparaison.toml est un test de l'atelier.
    let mut m = monde(ConfigMonde {
        billes_essai: 20,
        ..config_creatures(20, TypeCerveau::Hasard)
    });
    let max = Energie::depuis_unites(3000.0);
    for _ in 0..20_000 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), max, "pas {}", m.nombre_de_pas());
        assert!(m.reservoir() >= Energie::ZERO);
    }
    let s = m.statistiques();
    assert!(s.morts > 0, "au moins une mort");
    assert!(s.granules_de_carcasse > 0, "au moins une carcasse");
    assert!((s.energie_totale - 3000.0).abs() < 1e-9);
}

#[test]
fn perception_dans_le_monde_oeil_gauche_et_oeil_droit() {
    let mut m = monde_vide();
    let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
    poser_granule(&mut m, Vec2::new(108.0, 104.0)); // devant, à gauche
    m.percevoir();
    let entrees = &creature(&m, id).entrees;
    assert!(
        entrees[0] > entrees[1],
        "gauche {} > droit {}",
        entrees[0],
        entrees[1]
    );
    assert!((0.0..=1.0).contains(&entrees[0]));

    // Granule derrière : rien.
    let mut m = monde_vide();
    let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
    poser_granule(&mut m, Vec2::new(95.0, 100.0));
    m.percevoir();
    assert_eq!(creature(&m, id).entrees, vec![0.0, 0.0]);
}

/// Monde vide avec la prédation active (trois canaux par œil).
fn monde_vide_predation() -> Monde {
    monde(ConfigMonde {
        granules_initiales: 0,
        debit_nourriture: 0.0,
        predation: ConfigPredation {
            actif: true,
            ..ConfigPredation::default()
        },
        ..ConfigMonde::default()
    })
}

/// Pose une créature immobile de rayon `rayon`, avec ou sans mâchoire.
fn poser_corps(m: &mut Monde, position: Vec2, rayon: f32, arme: bool) -> Identifiant {
    let mut genome = Genome::immobile(&m.config.creatures);
    genome.rayon = rayon;
    genome.machoire = arme.then_some(crate::genome::Machoire { taille: 0.6 });
    assert!(m.ajouter_creature(position, 0.0, genome, false, OrigineCreature::Depart));
    m.creatures.last().unwrap().id
}

#[test]
fn le_canal_danger_voit_une_creature_armee_plus_grosse_et_petite_creature_l_inverse() {
    // Entrées de l'observateur (rayon 1,5, regarde vers +x), pour une
    // autre créature posée droit devant : par œil, nourriture, petite
    // créature, danger.
    let vu = |rayon: f32, arme: bool| {
        let mut m = monde_vide_predation();
        let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, false);
        poser_corps(&mut m, Vec2::new(108.0, 100.0), rayon, arme);
        m.percevoir();
        let e = &creature(&m, moi).entrees;
        assert_eq!(e.len(), 6, "2 yeux × 3 canaux");
        assert_eq!(e[0..3], e[3..6], "symétrique : droit devant");
        assert_eq!(e[0], 0.0, "aucune granule");
        (e[1] > 0.0, e[2] > 0.0)
    };
    // (petite créature, danger)
    assert_eq!(vu(2.0, true), (false, true), "armée et plus grosse");
    assert_eq!(vu(2.0, false), (false, false), "plus grosse, sans arme");
    assert_eq!(vu(1.0, true), (true, false), "armée mais plus petite");
    assert_eq!(vu(1.0, false), (true, false), "plus petite");
    // Rapport de taille 0,8 (choix A) : la même taille n'est ni une
    // proie ni un danger ; 1,2 = 1,5 × 0,8 est encore une proie, et
    // 1,875 (1,5 = 1,875 × 0,8) encore un danger.
    assert_eq!(vu(1.5, true), (false, false), "armée, même taille");
    assert_eq!(vu(1.2, false), (true, false), "à la limite des proies");
    assert_eq!(vu(1.875, true), (false, true), "à la limite des dangers");
}

#[test]
fn une_creature_ne_se_voit_pas_et_derriere_on_ne_voit_rien() {
    let mut m = monde_vide_predation();
    let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
    poser_corps(&mut m, Vec2::new(94.0, 100.0), 1.0, true); // derrière
    m.percevoir();
    assert_eq!(creature(&m, moi).entrees, vec![0.0; 6]);
}

/// Donne une mâchoire de taille `taille` et le régime `regime` à la
/// créature `id` (directement : le phénotype ne change pas ici, seul
/// compte ce que lit l'étape des morsures).
fn armer(m: &mut Monde, id: Identifiant, taille: f32, regime: f32) {
    let c = m.creatures.iter_mut().find(|c| c.id == id).unwrap();
    c.genome.machoire = Some(crate::genome::Machoire { taille });
    c.genome.regime = regime;
}

fn creature_mut(m: &mut Monde, id: Identifiant) -> &mut Creature {
    m.creatures.iter_mut().find(|c| c.id == id).unwrap()
}

#[test]
fn la_digestion_depend_du_regime_et_le_reste_va_au_reservoir() {
    for (regime, attendu) in [(0.0, 10.0), (0.25, 7.5), (1.0, 0.0)] {
        let mut m = monde_vide_predation();
        let id = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, false);
        creature_mut(&mut m, id).genome.regime = regime;
        // Granule juste devant la bouche (à l'avant du corps).
        poser_granule(&mut m, Vec2::new(101.6, 100.0));
        let (avant, reservoir) = (creature(&m, id).energie, m.reservoir);
        m.repas();
        let gain = creature(&m, id).energie - avant;
        assert_eq!(gain, Energie::depuis_unites(attendu), "régime {regime}");
        assert_eq!(
            m.reservoir - reservoir,
            Energie::depuis_unites(10.0) - gain,
            "le non-assimilé va au réservoir"
        );
    }
}

#[test]
fn une_carcasse_se_digere_aussi_comme_de_la_viande() {
    // Rendement 0,9 : régime 0 → 10 (comme une plante) ; régime 0,5 →
    // 10 × (0,5 + 0,5 × 0,9) = 9,5 ; régime 1 → 9. Sans les charognes,
    // la même carcasse donne 10 × (1 − régime).
    for (charognes, regime, attendu) in [
        (true, 0.0, 10.0),
        (true, 0.5, 9.5),
        (true, 1.0, 9.0),
        (false, 0.5, 5.0),
        (false, 1.0, 0.0),
    ] {
        let mut m = monde_vide_predation();
        m.config.predation.rendement_predation = 0.9;
        m.config.predation.carcasse_comme_viande = charognes;
        let id = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, false);
        creature_mut(&mut m, id).genome.regime = regime;
        m.reservoir -= m.energie_par_granule;
        m.creer_granule(Vec2::new(101.6, 100.0), OrigineGranule::Carcasse);
        let (avant, reservoir) = (creature(&m, id).energie, m.reservoir);
        m.repas();
        let gain = creature(&m, id).energie - avant;
        assert_eq!(
            gain,
            Energie::depuis_unites(attendu),
            "charognes {charognes}, régime {regime}"
        );
        assert_eq!(
            m.reservoir - reservoir,
            Energie::depuis_unites(10.0) - gain,
            "le non-assimilé va au réservoir"
        );
    }
}

/// Un mordeur (rayon 1,5, regardant vers +x) en (100, 100) et une
/// victime de rayon `rayon` en `position`.
fn face_a_face(rayon: f32, position: Vec2, regime: f32) -> (Monde, Identifiant, Identifiant) {
    let mut m = monde_vide_predation();
    let mordeur = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
    armer(&mut m, mordeur, 0.5, regime);
    let victime = poser_corps(&mut m, position, rayon, false);
    (m, mordeur, victime)
}

#[test]
fn une_morsure_prend_a_la_victime_et_le_mordeur_assimile_selon_son_regime() {
    let dt = 0.0333333;
    // Mâchoire en (101,5 ; 100) ; victime de rayon 1 à 1,1 de là (≤ 1,3).
    let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
    let total = m.energie_totale_exacte();
    let (avant_m, avant_v) = (creature(&m, mordeur).energie, creature(&m, victime).energie);
    m.morsures(dt);
    let prise = Energie::depuis_unites(m.config.predation.force_morsure * 0.5 * dt);
    assert_eq!(avant_v - creature(&m, victime).energie, prise);
    assert_eq!(
        creature(&m, mordeur).energie - avant_m,
        prise.part(m.config.predation.rendement_predation),
        "carnivore pur : tout le rendement"
    );
    assert_eq!(m.energie_totale_exacte(), total);
    assert_eq!(m.statistiques_predation().morsures, 1);

    // Un herbivore pur muni d'une mâchoire mord, mais ne gagne rien.
    let (mut m, mordeur, _) = face_a_face(1.0, Vec2::new(102.6, 100.0), 0.0);
    let avant = creature(&m, mordeur).energie;
    m.morsures(dt);
    assert_eq!(creature(&m, mordeur).energie, avant);
    assert_eq!(m.statistiques_predation().morsures, 1);
}

#[test]
fn le_releve_compte_les_proies_mordables_a_portee_de_vue() {
    let mut m = monde_vide_predation();
    let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
    let portee = creature(&m, moi)
        .plan
        .organes_de_type(TypeOrgane::Oeil)
        .map(|o| o.portee)
        .fold(0.0f32, f32::max);
    assert!(portee > 4.0);
    // Deux proies à portée (rayon ≤ 1,2), une trop loin, une trop grosse.
    poser_corps(&mut m, Vec2::new(103.0, 100.0), 1.0, false);
    poser_corps(&mut m, Vec2::new(100.0, 100.0 - portee * 0.9), 1.2, false);
    poser_corps(&mut m, Vec2::new(100.0 + portee * 1.2, 100.0), 1.0, false);
    poser_corps(&mut m, Vec2::new(96.0, 100.0), 1.3, false);
    let releves = m.bilans_vivantes();
    let r = releves.iter().find(|r| r.id == moi).unwrap();
    assert_eq!(r.proies_a_portee, 2);
    assert_eq!(r.fin, Fin::Vivante);
    assert_eq!(r.machoire, 0.6);
}

#[test]
fn pas_de_morsure_par_l_arriere_ni_sur_plus_gros_ni_trop_loin() {
    for (rayon, position, cas) in [
        (1.0, Vec2::new(97.4, 100.0), "par l'arrière"),
        (2.0, Vec2::new(103.6, 100.0), "plus grosse"),
        (1.0, Vec2::new(103.0, 100.0), "trop loin (1,5 > 1,3)"),
    ] {
        let (mut m, _, victime) = face_a_face(rayon, position, 1.0);
        let avant = creature(&m, victime).energie;
        m.morsures(0.0333333);
        assert_eq!(creature(&m, victime).energie, avant, "{cas}");
        assert_eq!(m.statistiques_predation().morsures, 0, "{cas}");
    }
}

#[test]
fn une_victime_mordue_jusqu_a_zero_meurt_tuee_et_son_corps_va_au_mordeur() {
    let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
    let total = m.energie_totale_exacte();
    let r = m.config.predation.rendement_predation;
    // La victime n'a presque plus de réserve ; le reste au réservoir.
    let v = creature_mut(&mut m, victime);
    let reste = v.energie - Energie(1);
    v.energie = Energie(1);
    let corps = v.energie_corps;
    m.reservoir += reste;
    let avant = creature(&m, mordeur).energie;
    m.morsures(0.0333333);
    let v = creature(&m, victime);
    assert!(v.morte);
    assert_eq!(v.tuee_par, Some(mordeur));
    assert_eq!(v.energie_corps, Energie::ZERO, "tout absorbé");
    assert_eq!(
        creature(&m, mordeur).energie - avant,
        Energie(1).part(r) + corps.part(r)
    );
    assert_eq!(creature(&m, mordeur).proies_tuees, 1);
    assert_eq!(m.energie_totale_exacte(), total);
    m.morts();
    m.compacter();
    let s = m.statistiques_predation();
    assert_eq!((s.morts_tuees, s.morts_famine), (1, 0));
    assert!(m.granules().is_empty(), "pas de carcasse");
    assert_eq!(m.energie_totale_exacte(), total);
}

#[test]
fn la_morsure_et_la_mort_tuee_passent_dans_le_journal_et_le_rejeu() {
    use crate::rejeu::{EnteteRejeu, ImageRejeu, Rejeu, decoder, encoder};
    let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
    let v = creature_mut(&mut m, victime);
    let reste = v.energie - Energie(1);
    v.energie = Energie(1);
    m.reservoir += reste;
    m.activer_journal();
    m.morsures(0.0333333);
    m.morts();
    let evenements = m.prendre_evenements();
    assert_eq!(
        evenements[0],
        Evenement::Morsure {
            mordeur,
            victime,
            energie: Energie(1)
        }
    );
    assert!(evenements.iter().any(|e| matches!(
        e,
        Evenement::Mort { id, tuee_par: Some(t), .. } if *id == victime && *t == mordeur
    )));
    m.compacter();
    // Aller-retour par le format de rejeu.
    let rejeu = Rejeu {
        version: crate::rejeu::VERSION_FORMAT,
        entete: EnteteRejeu::de(&m, String::new(), 1),
        images: vec![ImageRejeu::de(&m, evenements.clone())],
        controles: Vec::new(),
        fin: None,
        avertissement: None,
    };
    let lu = decoder(&encoder(&rejeu)).unwrap();
    assert!(lu.entete.predation);
    assert_eq!(lu.entete.nombre_canaux, 3);
    assert_eq!(lu.images[0].evenements, evenements);
    assert_eq!(lu.images[0].creatures[0].entrees.len(), 6);
}

#[test]
fn la_description_d_une_creature_donne_sa_machoire_son_regime_et_ses_proies() {
    let (mut m, mordeur, _) = face_a_face(1.0, Vec2::new(102.6, 100.0), 0.8);
    creature_mut(&mut m, mordeur).proies_tuees = 4;
    let d = crate::evenements::DescriptionCreature::de(creature(&m, mordeur));
    assert_eq!((d.machoire, d.regime, d.proies_tuees), (0.5, 0.8, 4));
    let mut m = monde_vide_predation();
    let proie = poser_corps(&mut m, Vec2::new(50.0, 50.0), 1.0, false);
    let d = crate::evenements::DescriptionCreature::de(creature(&m, proie));
    assert_eq!((d.machoire, d.regime, d.proies_tuees), (0.0, 0.0, 0));
}

#[test]
fn ce_que_le_mordeur_ne_peut_pas_absorber_devient_une_carcasse() {
    let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
    let total = m.energie_totale_exacte();
    let r = m.config.predation.rendement_predation;
    // Le mordeur est presque plein (1 unité de place) ; la victime aussi
    // a une énergie du corps plus grosse, pour faire une carcasse.
    let max = m.energie_max_creature;
    let place = Energie::depuis_unites(1.0);
    let ajout = max - place - creature(&m, mordeur).energie;
    creature_mut(&mut m, mordeur).energie += ajout;
    m.reservoir -= ajout;
    let v = creature_mut(&mut m, victime);
    let reste = v.energie - Energie(1);
    v.energie = Energie(1);
    let gros = Energie::depuis_unites(40.0) - v.energie_corps;
    v.energie_corps += gros;
    m.reservoir += reste - gros;
    m.morsures(0.0333333);
    assert_eq!(creature(&m, mordeur).energie, max);
    // Le rendement de 40, moins la place restée après la morsure.
    let carcasse = creature(&m, victime).energie_corps;
    assert_eq!(
        carcasse,
        Energie::depuis_unites(40.0).part(r) - (place - Energie(1).part(r))
    );
    m.morts();
    m.compacter();
    // Des granules de 10 entières (le reste va au réservoir).
    assert_eq!(m.granules().len() as i64, carcasse.milliemes() / 10_000);
    assert_eq!(m.energie_totale_exacte(), total);
}

#[test]
fn plusieurs_mordeurs_dans_l_ordre_des_identifiants_sans_rien_creer() {
    // Deux mordeurs face à face, la victime entre eux.
    let mut m = monde_vide_predation();
    let a = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
    armer(&mut m, a, 1.0, 1.0);
    let victime = poser_corps(&mut m, Vec2::new(102.6, 100.0), 1.0, false);
    let b = poser_corps(&mut m, Vec2::new(105.2, 100.0), 1.5, true);
    armer(&mut m, b, 1.0, 1.0);
    creature_mut(&mut m, b).corps.orientation = PI; // regarde vers −x
    let total = m.energie_totale_exacte();
    // Assez de réserve pour deux morsures : chacun mord.
    m.morsures(0.0333333);
    assert_eq!(m.statistiques_predation().morsures, 2);
    assert_eq!(m.energie_totale_exacte(), total);
    // Plus qu'un millième : le premier (a, plus petit identifiant) tue,
    // le second ne mord plus une morte.
    let v = creature_mut(&mut m, victime);
    let reste = v.energie - Energie(1);
    v.energie = Energie(1);
    m.reservoir += reste;
    m.morsures(0.0333333);
    assert_eq!(creature(&m, victime).tuee_par, Some(a));
    assert_eq!(m.statistiques_predation().morsures, 3);
    assert_eq!(
        (creature(&m, a).proies_tuees, creature(&m, b).proies_tuees),
        (1, 0)
    );
    assert_eq!(m.energie_totale_exacte(), total);
}

#[test]
fn avec_la_predation_les_yeux_et_la_machoire_coutent() {
    let c = ConfigCreatures::default();
    let mut genome = Genome::braitenberg(&c);
    genome.machoire = Some(crate::genome::Machoire { taille: 0.5 });
    let mut p = ConfigPredation::default();
    // Sans prédation : coûts de l'étape 5a, mâchoire gratuite.
    let sans = genome.phenotype(&c, &p).unwrap();
    assert_eq!(sans.cout_yeux, 2.0 * c.cout_oeil);
    assert_eq!(sans.cout_machoire, 0.0);
    assert_eq!(sans.cerveau.nombre_entrees, 2);
    // Avec : chaque œil coûte 1 + 0,2 × 2 = 1,4 fois plus ; la mâchoire
    // coûte cout_machoire × taille.
    p.actif = true;
    let avec = genome.phenotype(&c, &p).unwrap();
    assert!((avec.cout_yeux - 2.0 * c.cout_oeil * 1.4).abs() < 1e-7);
    assert!((avec.cout_machoire - p.cout_machoire * 0.5).abs() < 1e-7);
    assert_eq!(avec.cerveau.nombre_entrees, 6);
}

#[test]
fn un_genome_qui_utilise_le_canal_danger_est_refuse_sans_predation() {
    let c = ConfigCreatures::default();
    let mut genome = Genome::immobile(&c);
    genome.cables.push(crate::genome::CableGene {
        source: RefNeurone::Entree {
            paire: genome.paires_yeux[0].id,
            cote: Cote::Gauche,
            canal: 2,
        },
        cible: RefNeurone::Sortie { cote: Cote::Gauche },
        poids: 1.0,
        actif: true,
    });
    genome.valider().unwrap();
    let config = ConfigMonde {
        creatures: ConfigCreatures {
            nombre: 3,
            ..c.clone()
        },
        ..ConfigMonde::default()
    };
    let erreur = Monde::nouveau_avec_genome(config.clone(), genome.clone()).unwrap_err();
    assert!(erreur.to_string().contains("sans prédation"), "{erreur}");
    let avec = ConfigMonde {
        predation: ConfigPredation {
            actif: true,
            ..ConfigPredation::default()
        },
        ..config
    };
    assert!(Monde::nouveau_avec_genome(avec, genome).is_ok());
}

#[test]
fn braitenberg_mange_une_granule_devant_a_gauche_en_moins_de_300_pas() {
    let mut m = monde_vide();
    let id = poser_creature(
        &mut m,
        Vec2::new(100.0, 100.0),
        0.0,
        TypeCerveau::Braitenberg,
    );
    let granule = Vec2::new(100.0, 100.0) + Vec2::depuis_angle(0.5) * 10.0;
    poser_granule(&mut m, granule);
    for _ in 0..300 {
        m.pas();
        if creature(&m, id).granules_mangees == 1 {
            assert!(m.granules().is_empty());
            return;
        }
    }
    panic!("la granule n'a pas été mangée en 300 pas");
}

#[test]
fn commandes_egales_trajectoire_droite() {
    let mut m = monde_vide();
    let id = poser_creature(&mut m, Vec2::new(50.0, 100.0), 0.0, TypeCerveau::Immobile);
    commandes_constantes(&mut m, id, 0.5, 0.5);
    for _ in 0..200 {
        m.pas();
    }
    let c = &creature(&m, id).corps;
    assert!(c.position.x > 55.0, "a avancé : {}", c.position.x);
    assert!(
        (c.position.y - 100.0).abs() < 1e-4,
        "tout droit : {}",
        c.position.y
    );
    assert!(c.orientation.abs() < 1e-6);
}

#[test]
fn commande_droite_plus_forte_la_creature_tourne_a_gauche() {
    let mut m = monde_vide();
    let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
    commandes_constantes(&mut m, id, 0.2, 0.8);
    for _ in 0..10 {
        m.pas();
    }
    let c = &creature(&m, id).corps;
    assert!(
        c.orientation > 0.0 && c.orientation < PI,
        "orientation {}",
        c.orientation
    );
    assert!(c.position.y > 100.0, "dérive vers la gauche");
}

#[test]
fn une_granule_dans_la_bouche_est_mangee_et_transfere_exactement_son_energie() {
    let mut m = monde_vide();
    let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
    poser_granule(&mut m, Vec2::new(101.5, 100.0)); // sur la bouche
    let avant = creature(&m, id).energie;
    m.pas();
    let c = creature(&m, id);
    assert_eq!(c.granules_mangees, 1);
    assert_eq!(c.energie_mangee, Energie::depuis_unites(10.0));
    // + 10 mangés − 0,02 de dépense (0,6 par seconde × 1/30 s).
    assert_eq!(c.energie, avant + Energie(10_000) - Energie(20));
    assert!(m.granules().is_empty());
    assert!(m.granules_proches(Vec2::new(101.5, 100.0), 1.0).is_empty());
    assert_eq!(m.statistiques().granules_mangees, 1);
}

#[test]
fn une_creature_rassasiee_ne_mange_pas() {
    let mut m = monde_vide();
    let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
    // Réserve portée à energie_max (prise dans le réservoir).
    let manque = m.energie_max_creature - creature(&m, id).energie;
    m.reservoir -= manque;
    m.creatures[0].energie += manque;
    poser_granule(&mut m, Vec2::new(101.5, 100.0));
    m.pas();
    assert_eq!(creature(&m, id).granules_mangees, 0);
    assert_eq!(m.granules().len(), 1);
}

#[test]
fn deux_creatures_ne_mangent_jamais_la_meme_granule() {
    let mut m = monde_vide();
    // Face à face, bouches au même point (101,5 ; 100).
    let a = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
    let b = poser_creature(&mut m, Vec2::new(103.0, 100.0), PI, TypeCerveau::Immobile);
    poser_granule(&mut m, Vec2::new(101.5, 100.0));
    m.pas();
    assert_eq!(
        creature(&m, a).granules_mangees,
        1,
        "la plus petite identité d'abord"
    );
    assert_eq!(creature(&m, b).granules_mangees, 0);
    assert_eq!(m.statistiques().granules_mangees, 1);
    assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(10_000.0));
}

#[test]
fn une_creature_immobile_affamee_meurt_et_laisse_une_carcasse() {
    let mut m = monde_vide();
    let position = Vec2::new(100.0, 100.0);
    poser_creature(&mut m, position, 0.0, TypeCerveau::Immobile);
    // 50 / (0,5 + 2 × 0,05) = 83,3 s, soit 2 500 pas de 0,02.
    let attendu = 2500;
    for _ in 0..attendu - 1 {
        m.pas();
    }
    assert_eq!(
        m.creatures().len(),
        1,
        "encore vivante au pas {}",
        attendu - 1
    );
    m.pas();
    assert!(m.creatures().is_empty(), "morte au pas {attendu}");

    let s = m.statistiques();
    assert_eq!(s.morts, 1);
    assert!((s.duree_de_vie_moyenne_mortes - 2500.0 * 0.0333333).abs() < 1e-3);
    // Carcasse : energie_corps = 20 → 2 granules de 10, aucun reliquat.
    assert_eq!(m.granules().len(), 2);
    assert_eq!(s.granules_de_carcasse, 2);
    for g in m.granules() {
        assert!((g.position - position).norme() <= RAYON_CARCASSE * 1.5 + 1e-4);
    }
    assert_eq!(
        m.reservoir(),
        Energie::depuis_unites(10_000.0) - Energie::depuis_unites(20.0)
    );
    assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(10_000.0));
}

#[test]
fn le_reliquat_d_une_carcasse_retourne_au_reservoir() {
    let mut m = monde(ConfigMonde {
        granules_initiales: 0,
        debit_nourriture: 0.0,
        creatures: ConfigCreatures {
            energie_corps: 25.0,
            ..ConfigCreatures::default()
        },
        ..ConfigMonde::default()
    });
    poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
    while !m.creatures().is_empty() {
        m.pas();
    }
    // 25 → 2 granules de 10, 5 retournent au réservoir.
    assert_eq!(m.granules().len(), 2);
    assert_eq!(
        m.reservoir(),
        Energie::depuis_unites(10_000.0) - Energie::depuis_unites(20.0)
    );
}

#[test]
fn retraits_groupes_apres_un_repas_les_vec_restent_tries() {
    let mut m = monde_vide();
    let mut mangees = Vec::new();
    for k in 0..3 {
        let y = 50.0 + 20.0 * k as f32;
        poser_creature(&mut m, Vec2::new(100.0, y), 0.0, TypeCerveau::Immobile);
        mangees.push(poser_granule(&mut m, Vec2::new(101.5, y)));
        poser_granule(&mut m, Vec2::new(150.0, y)); // hors de portée
    }
    m.pas();
    assert_eq!(m.statistiques().granules_mangees, 3);
    assert_eq!(m.granules().len(), 3);
    assert!(m.granules().windows(2).all(|w| w[0].id < w[1].id));
    assert!(m.creatures().windows(2).all(|w| w[0].id < w[1].id));
    for (id, k) in mangees.iter().zip(0..) {
        assert!(m.granules().iter().all(|g| g.id != *id));
        let bouche = Vec2::new(101.5, 50.0 + 20.0 * k as f32);
        assert!(!m.granules_proches(bouche, 0.0).contains(id));
    }
}

#[test]
fn creatures_et_billes_se_heurtent() {
    let mut m = monde(ConfigMonde {
        granules_initiales: 0,
        debit_nourriture: 0.0,
        billes_essai: 1,
        ..ConfigMonde::default()
    });
    let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
    m.billes[0].corps.position = Vec2::new(101.0, 100.0);
    m.billes[0].corps.vitesse = Vec2::ZERO;
    m.pas();
    let d = (creature(&m, id).corps.position - m.billes()[0].corps.position).norme();
    assert!(d >= 2.5 - 1e-4, "séparées : {d}");
}

#[test]
fn meme_graine_meme_empreinte_avec_creatures_et_billes() {
    let config = ConfigMonde {
        billes_essai: 100,
        ..config_creatures(20, TypeCerveau::Braitenberg)
    };
    let mut a = monde(config.clone());
    let mut b = monde(config.clone());
    let mut c = monde(ConfigMonde {
        graine: 43,
        ..config
    });
    for _ in 0..20_000 {
        a.pas();
        b.pas();
        c.pas();
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert_ne!(a.empreinte(), c.empreinte());
}

#[test]
fn les_creatures_hasard_tirent_des_commandes_differentes() {
    let mut m = monde(config_creatures(3, TypeCerveau::Hasard));
    m.pas();
    let commandes: Vec<_> = m.creatures().iter().map(|c| c.commandes.clone()).collect();
    assert_ne!(commandes[0], commandes[1]);
    assert!(commandes.iter().flatten().all(|c| (0.0..=1.0).contains(c)));
}

#[test]
fn bilan_des_creatures() {
    let mut m = monde(config_creatures(5, TypeCerveau::Immobile));
    for _ in 0..100 {
        m.pas();
    }
    let bilan = m.bilan_creatures();
    assert_eq!(bilan.nees, 5);
    assert_eq!(bilan.survivantes, 5);
    assert_eq!(bilan.somme_des_ages, 500);
}

#[test]
fn le_rapport_de_demarrage_signale_un_reservoir_insuffisant() {
    // Complet : rien à signaler.
    let (_, rapport) =
        Monde::nouveau_avec_rapport(config_creatures(20, TypeCerveau::Braitenberg)).unwrap();
    assert!(rapport.complet());
    assert_eq!(rapport.avertissement(), None);

    // 1 000 créatures de 70 et 50 granules de 10 dans un budget de 3 000 :
    // 42 créatures (2 940), puis 6 granules avec les 60 restants ;
    // il manque 70 500 − 3 000 = 67 500.
    let (m, rapport) =
        Monde::nouveau_avec_rapport(config_creatures(1000, TypeCerveau::Braitenberg)).unwrap();
    assert_eq!(rapport.creatures_demandees, 1000);
    assert_eq!(rapport.creatures_creees, 42);
    assert_eq!(m.creatures().len(), 42);
    assert_eq!(rapport.granules_creees, 6);
    assert_eq!(rapport.energie_manquante, Energie::depuis_unites(67_500.0));
    let message = rapport.avertissement().unwrap();
    assert!(
        message.contains("42 créatures créées sur 1000 demandées"),
        "{message}"
    );
    assert!(message.contains("67500.000"), "{message}");
}

// --- Étape 5a : évolution ----------------------------------------------

use crate::config::ConfigEvolution;
use crate::creature::OrigineCreature;

/// Petit monde d'évolution : 80 × 80, nourriture abondante.
fn config_evolution(population_initiale: u32) -> ConfigMonde {
    ConfigMonde {
        graine: 3,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 6000.0,
        debit_nourriture: 4.0,
        granules_initiales: 200,
        evolution: ConfigEvolution {
            actif: true,
            population_initiale,
            population_min: 5,
            population_max: 40,
            ..ConfigEvolution::default()
        },
        ..ConfigMonde::default()
    }
}

/// Donne à la créature `rang` assez de réserve (+70, pris dans le
/// réservoir) et d'âge pour se reproduire.
fn rendre_feconde(m: &mut Monde, rang: usize) {
    let ajout = Energie::depuis_unites(70.0);
    m.reservoir -= ajout;
    let c = &mut m.creatures[rang];
    c.energie += ajout;
    c.age = 1000;
}

#[test]
fn avec_l_evolution_les_fondateurs_naissent_avec_le_genome_de_depart() {
    let m = monde(ConfigMonde {
        creatures: ConfigCreatures {
            nombre: 3, // ignoré quand l'évolution est active
            ..ConfigCreatures::default()
        },
        ..config_evolution(10)
    });
    assert_eq!(m.creatures().len(), 10);
    for c in m.creatures() {
        assert!(c.genome.cables.is_empty());
        assert_eq!(c.genome.paires_yeux.len(), 1);
        assert_eq!(c.origine, OrigineCreature::Depart);
        assert_eq!((c.parent, c.generation, c.fondateur), (None, 0, c.id));
        assert_eq!(c.cout_cerveau, 0.0, "ni câble ni neurone caché");
    }
    assert_ne!(
        m.creatures[0].genome.biais_sorties,
        m.creatures[1].genome.biais_sorties
    );
}

#[test]
fn la_reproduction_deplace_l_energie_sans_en_creer() {
    let mut m = monde(config_evolution(1));
    rendre_feconde(&mut m, 0);
    m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
    m.creatures[0].corps.orientation = 0.0;
    let budget = m.energie_totale_exacte();
    let parent_avant = m.creatures[0].energie;
    let reservoir_avant = m.reservoir;
    m.reproduction();

    assert_eq!(m.creatures.len(), 2);
    let (parent, petit) = (&m.creatures[0], &m.creatures[1]);
    let cout = Energie::depuis_unites(m.config.evolution.cout_reproduction);
    assert_eq!(
        petit.energie,
        Energie::depuis_unites(m.config.creatures.energie_initiale)
    );
    assert_eq!(
        petit.energie_corps,
        petit.genome.energie_corps(&m.config.creatures)
    );
    assert_eq!(
        parent.energie,
        parent_avant - (petit.energie_totale() + cout),
        "le parent paie tout"
    );
    assert_eq!(
        m.reservoir,
        reservoir_avant + cout,
        "le réservoir reçoit le coût"
    );
    assert_eq!(m.energie_totale_exacte(), budget);

    // Parenté.
    assert!(petit.id > parent.id);
    assert_eq!(petit.parent, Some(parent.id));
    assert_eq!(petit.generation, 1);
    assert_eq!(petit.fondateur, parent.fondateur);
    assert_eq!(petit.origine, OrigineCreature::Reproduction);
    assert_eq!(parent.descendants, 1);
    assert_eq!(m.statistiques_evolution().naissances, 1);

    // Juste derrière le parent, même orientation.
    assert_eq!(petit.corps.orientation, 0.0);
    let attendue = Vec2::new(40.0 - (parent.corps.rayon + petit.corps.rayon), 40.0);
    assert!((petit.corps.position - attendue).norme() < 1e-4);

    // Le génome du petit : celui du parent, muté avec le générateur du
    // petit.
    let mut attendu = parent.genome.clone();
    let mut generateur = rng::deriver(m.config.graine, petit.id);
    mutation::muter(
        &mut attendu,
        &m.config.evolution,
        &m.config.predation,
        &mut generateur,
    );
    assert_eq!(petit.genome, attendu);
}

#[test]
fn pas_de_reproduction_trop_jeune_trop_pauvre_ou_population_pleine() {
    // Trop jeune (moins de 5 s).
    let mut m = monde(config_evolution(1));
    rendre_feconde(&mut m, 0);
    m.creatures[0].age = 10;
    m.reproduction();
    assert_eq!(m.creatures.len(), 1);

    // Réserve (50) sous le seuil (100).
    let mut m = monde(config_evolution(1));
    m.creatures[0].age = 1000;
    m.reproduction();
    assert_eq!(m.creatures.len(), 1);

    // Population au maximum.
    let mut config = config_evolution(2);
    config.evolution.population_min = 1;
    config.evolution.population_max = 2;
    let mut m = monde(config);
    rendre_feconde(&mut m, 0);
    rendre_feconde(&mut m, 1);
    m.reproduction();
    assert_eq!(m.creatures.len(), 2);
}

#[test]
fn avec_une_reserve_a_garder_le_parent_attend_d_en_avoir_assez() {
    // Petit à environ 80 (50 de réserve, 20 de corps, 10 de coût) ;
    // le parent doit garder 50 : il lui faut environ 130.
    let mut config = config_evolution(1);
    config.evolution.reserve_apres_naissance = 50.0;
    let mut m = monde(config);
    rendre_feconde(&mut m, 0); // 120 : il resterait environ 40
    m.reproduction();
    assert_eq!(m.creatures.len(), 1, "il attend");

    let ajout = Energie::depuis_unites(20.0);
    m.reservoir -= ajout;
    m.creatures[0].energie += ajout; // 140 : il restera environ 60
    let budget = m.energie_totale_exacte();
    m.reproduction();
    assert_eq!(m.creatures.len(), 2, "il se reproduit");
    assert!(m.creatures[0].energie >= Energie::depuis_unites(50.0));
    assert_eq!(m.energie_totale_exacte(), budget);
}

#[test]
fn une_reserve_a_garder_negative_est_refusee() {
    let mut config = config_evolution(1);
    config.evolution.reserve_apres_naissance = -1.0;
    let erreur = config.valider().unwrap_err();
    assert!(
        erreur.problemes[0].contains("reserve_apres_naissance"),
        "{erreur}"
    );
}

/// Met la créature `rang` à bout de réserve (1 millième) : elle meurt
/// pendant le prochain pas. Le reste de sa réserve va à `destination`.
fn epuiser(m: &mut Monde, rang: usize, vers_le_reservoir: bool) {
    let reste = m.creatures[rang].energie - Energie(1);
    m.creatures[rang].energie = Energie(1);
    if vers_le_reservoir {
        m.reservoir += reste;
    } else {
        m.creatures[0].energie += reste;
    }
}

#[test]
fn sous_le_plancher_la_population_y_revient_au_pas_suivant() {
    let mut m = monde(config_evolution(6)); // plancher : 5
    let mortes = [m.creatures[1].id, m.creatures[3].id];
    epuiser(&mut m, 1, true);
    epuiser(&mut m, 3, true);
    m.pas();
    assert_eq!(m.creatures().len(), 5, "6 − 2 mortes + 1 réensemencement");
    assert_eq!(m.statistiques_evolution().reensemencements, 1);
    let nouvelle = m.creatures().last().unwrap();
    assert_eq!(nouvelle.origine, OrigineCreature::Reensemencement);
    assert_eq!(
        (nouvelle.parent, nouvelle.generation, nouvelle.fondateur),
        (None, 0, nouvelle.id)
    );
    // Les deux mortes sont dans l'archive ; le génome vient de là.
    assert_eq!(m.archive().len(), 2);
    assert!(m.archive().iter().all(|a| mortes.contains(&a.id)));
    assert!(m.archive().iter().any(|a| a.genome == nouvelle.genome));
    assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(6000.0));
}

/// Donne une mâchoire et un régime carnivore au génome de la créature
/// `rang` (seulement pour la classer : rien d'autre ne change à cette
/// étape).
fn rendre_carnivore(m: &mut Monde, rang: usize) {
    m.creatures[rang].genome.machoire = Some(crate::genome::Machoire { taille: 0.6 });
    m.creatures[rang].genome.regime = 0.9;
}

#[test]
fn le_plancher_ne_reensemence_que_des_herbivores_par_defaut() {
    // Une carnivore et une herbivore meurent : le plancher (5) ne peut
    // reprendre que l'herbivore.
    let mut m = monde(config_evolution(6));
    rendre_carnivore(&mut m, 1);
    let herbivore = m.creatures[3].genome.clone();
    epuiser(&mut m, 1, true);
    epuiser(&mut m, 3, true);
    m.pas();
    assert_eq!(m.archive().len(), 2);
    let s = m.statistiques_evolution();
    assert_eq!(s.reensemencements_par_classe, [1, 0, 0]);
    assert_eq!(m.creatures().last().unwrap().genome, herbivore);

    // Deux carnivores meurent : l'archive n'a aucun génome permis, le
    // plancher prend le génome de départ (herbivore).
    let mut m = monde(config_evolution(6));
    rendre_carnivore(&mut m, 1);
    rendre_carnivore(&mut m, 3);
    epuiser(&mut m, 1, true);
    epuiser(&mut m, 3, true);
    m.pas();
    let nouvelle = m.creatures().last().unwrap();
    assert_eq!(nouvelle.genome.classe(), Classe::Herbivore);
    assert_eq!(nouvelle.genome.machoire, None);
    assert_eq!(
        m.statistiques_evolution().reensemencements_par_classe,
        [1, 0, 0]
    );
}

#[test]
fn avant_plancher_predateurs_jusqu_a_le_plancher_peut_reprendre_un_carnivore() {
    let mut config = config_evolution(6);
    config.evolution.plancher_predateurs_jusqu_a = 3600.0;
    let mut m = monde(config);
    rendre_carnivore(&mut m, 1);
    rendre_carnivore(&mut m, 3);
    epuiser(&mut m, 1, true);
    epuiser(&mut m, 3, true);
    m.pas();
    let nouvelle = m.creatures().last().unwrap();
    assert_eq!(nouvelle.genome.classe(), Classe::Carnivore);
    assert_eq!(
        m.statistiques_evolution().reensemencements_par_classe,
        [0, 0, 1]
    );
    assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(6000.0));
}

#[test]
fn sans_reserve_dans_le_reservoir_pas_de_reensemencement() {
    let mut m = monde(config_evolution(6));
    // Tout le réservoir passe dans la réserve de la créature 0.
    let reservoir = m.reservoir;
    m.reservoir = Energie::ZERO;
    m.creatures[0].energie += reservoir;
    epuiser(&mut m, 1, false);
    epuiser(&mut m, 3, false);
    m.pas();
    assert_eq!(m.creatures().len(), 4);
    assert_eq!(m.statistiques_evolution().reensemencements, 0);
    assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(6000.0));
}

#[test]
fn l_archive_garde_les_plus_feconds_dans_l_ordre() {
    let mut m = monde(config_evolution(1));
    let genome = m.creatures[0].genome.clone();
    // 60 mortes, de 0 à 6 descendants (identifiant modulo 7).
    for id in 1..=60u64 {
        m.archiver(EntreeArchive {
            id,
            descendants: (id % 7) as u32,
            generation: 0,
            fondateur: id,
            genome: genome.clone(),
        });
    }
    let cles: Vec<(u32, u64)> = m.archive().iter().map(|a| (a.descendants, a.id)).collect();
    assert_eq!(cles.len(), TAILLE_ARCHIVE);
    // Descendants décroissants, puis identifiants croissants.
    assert!(
        cles.windows(2)
            .all(|w| w[0].0 > w[1].0 || (w[0].0 == w[1].0 && w[0].1 < w[1].1))
    );
    assert_eq!(cles[0], (6, 6));
    // 43 mortes ont de 2 à 6 descendants ; parmi les 9 qui en ont 1, les
    // 7 plus petits identifiants entrent ; aucune sans descendant.
    assert_eq!(*cles.last().unwrap(), (1, 43));
    assert!(cles.iter().all(|&(d, _)| d > 0));
}

#[test]
fn le_prix_du_cerveau_ne_compte_qu_avec_l_evolution() {
    // Sans évolution : Braitenberg garde les coûts de l'étape 3.
    let m = monde(config_creatures(1, TypeCerveau::Braitenberg));
    assert_eq!(m.creatures[0].cout_cerveau, 0.0);
    // Avec : 2 câbles actifs, aucun neurone caché.
    let mut m = monde(config_evolution(0));
    let genome = Genome::braitenberg(&m.config.creatures);
    assert!(m.ajouter_creature(
        Vec2::new(40.0, 40.0),
        0.0,
        genome,
        false,
        OrigineCreature::Depart
    ));
    assert_eq!(
        m.creatures[0].cout_cerveau,
        2.0 * m.config.evolution.cout_cable
    );
}

/// Monde d'évolution riche et bon marché, pour voir en peu de pas des
/// naissances, des morts et des réensemencements (plancher au-dessus de
/// la population de départ).
fn config_evolution_vivante() -> ConfigMonde {
    let mut config = config_evolution(10);
    config.energie_totale_max = 8000.0;
    config.granules_initiales = 400;
    config.debit_nourriture = 10.0;
    config.creatures.cout_base = 0.1;
    config.creatures.cout_deplaceur = 0.1;
    config.evolution.population_min = 12;
    config
}

#[test]
fn avec_la_predation_le_monde_reste_deterministe_et_ferme() {
    let mut config = config_evolution_vivante();
    config.predation = ConfigPredation {
        actif: true,
        // Mâchoires fréquentes, pour qu'elles apparaissent vite.
        proba_ajouter_machoire: 0.5,
        ..ConfigPredation::default()
    };
    let max = Energie::depuis_unites(8000.0);
    let mut a = monde(config.clone());
    let mut b = monde(config);
    for _ in 0..3_000 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert!(
        a.statistiques_evolution().naissances > 0,
        "aucune naissance"
    );
    assert!(
        a.creatures().iter().any(|c| c.genome.machoire.is_some()),
        "aucune mâchoire"
    );
    assert!(a.creatures().iter().all(|c| c.entrees.len() % 3 == 0));
}

#[test]
fn avec_des_morsures_et_des_morts_tuees_l_invariant_tient_a_chaque_pas() {
    let mut config = config_evolution_vivante();
    config.predation = ConfigPredation {
        actif: true,
        // Rapport 1 : la même taille se mord (le défaut, 0,8, l'interdit).
        rapport_taille_max: 1.0,
        ..ConfigPredation::default()
    };
    let mut m = monde(config);
    // Une créature sur deux devient carnivore (même taille : elle peut
    // mordre les autres, et ses petits hériteront de la mâchoire).
    for rang in (0..m.creatures.len()).step_by(2) {
        let id = m.creatures[rang].id;
        armer(&mut m, id, 1.0, 0.9);
    }
    let max = Energie::depuis_unites(8000.0);
    for _ in 0..10_000 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), max, "pas {}", m.nombre_de_pas());
    }
    let s = m.statistiques_predation();
    assert!(s.morsures > 0, "aucune morsure");
    assert!(s.morts_tuees > 0, "aucune mort tuée");
    assert!(s.energie_predation > 0.0);
    assert!(
        m.statistiques_evolution().naissances > 0,
        "aucune naissance"
    );
    assert!(m.statistiques().granules_de_carcasse > 0, "aucune carcasse");
}

#[test]
fn avec_l_evolution_l_invariant_tient_a_chaque_pas() {
    // Version courte ; la version longue (100 000 pas sur
    // config/evolution.toml) est un test ignoré de l'atelier.
    let mut m = monde(config_evolution_vivante());
    let max = Energie::depuis_unites(8000.0);
    for _ in 0..6_000 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), max, "pas {}", m.nombre_de_pas());
    }
    let s = m.statistiques_evolution();
    assert!(s.naissances > 0, "aucune naissance");
    assert!(s.reensemencements > 0, "aucun réensemencement");
    assert!(m.statistiques().morts > 0, "aucune mort");
}

#[test]
fn un_monde_avec_evolution_est_deterministe() {
    let config = config_evolution_vivante();
    let mut a = monde(config.clone());
    let mut b = monde(config.clone());
    let mut c = monde(ConfigMonde {
        graine: 4,
        ..config
    });
    for pas in 1..=2_000 {
        a.pas();
        b.pas();
        c.pas();
        if pas % 500 == 0 {
            assert_eq!(a.empreinte(), b.empreinte(), "pas {pas}");
            assert_ne!(a.empreinte(), c.empreinte(), "pas {pas}");
        }
    }
}

#[test]
fn un_monde_de_clones_de_braitenberg_est_le_monde_de_l_etape_3() {
    let config = config_creatures(20, TypeCerveau::Braitenberg);
    let genome = Genome::braitenberg(&config.creatures);
    let (mut clones, rapport) = Monde::nouveau_avec_genome(config.clone(), genome).unwrap();
    let mut reference = monde(config);
    assert_eq!(rapport.creatures_creees, 20);
    assert_eq!(clones.empreinte(), reference.empreinte());
    for _ in 0..500 {
        clones.pas();
        reference.pas();
    }
    assert_eq!(clones.empreinte(), reference.empreinte());
}

#[test]
fn les_clones_ont_tous_le_genome_donne_et_aucun_prix_de_cerveau() {
    // Le cerveau `hasard` de la configuration est ignoré : le génome pilote.
    let config = config_creatures(5, TypeCerveau::Hasard);
    let mut genome = Genome::braitenberg(&config.creatures);
    genome.rayon = 2.0;
    genome.paires_yeux[0].portee = 20.0;
    let (m, rapport) = Monde::nouveau_avec_genome(config, genome.clone()).unwrap();
    assert_eq!(m.creatures().len(), 5);
    assert_eq!(rapport.energie_manquante, Energie::ZERO);
    for c in m.creatures() {
        assert_eq!(c.genome, genome);
        assert!(matches!(c.pilote, Pilote::Cerveau(_)));
        assert_eq!(c.cout_cerveau, 0.0, "pas de prix du cerveau sans évolution");
        assert_eq!(c.origine, OrigineCreature::Depart);
    }
}

#[test]
fn un_monde_de_clones_refuse_un_genome_invalide_ou_l_evolution() {
    let config = config_creatures(5, TypeCerveau::Braitenberg);
    let mut genome = Genome::braitenberg(&config.creatures);
    genome.version = 99;
    let erreur = Monde::nouveau_avec_genome(config.clone(), genome).unwrap_err();
    assert!(erreur.to_string().contains("version 99"), "{erreur}");

    let mut genome = Genome::braitenberg(&config.creatures);
    genome.rayon = 9.0;
    let erreur = Monde::nouveau_avec_genome(config.clone(), genome).unwrap_err();
    assert!(erreur.to_string().contains("rayon"), "{erreur}");

    let mut avec_evolution = config.clone();
    avec_evolution.evolution.actif = true;
    let genome = Genome::braitenberg(&config.creatures);
    let erreur = Monde::nouveau_avec_genome(avec_evolution, genome).unwrap_err();
    assert!(
        erreur.to_string().contains("évolution inactive"),
        "{erreur}"
    );
}

/// Un prédateur pour les tests : rayon 1,5, mâchoire 0,6, régime 0,9,
/// câblage croisé sur le canal petite créature (canal 1).
fn predateur_de_test(c: &ConfigCreatures) -> Genome {
    let mut g = Genome::braitenberg(c);
    for cable in &mut g.cables {
        if let RefNeurone::Entree { canal, .. } = &mut cable.source {
            *canal = 1;
        }
    }
    g.machoire = Some(crate::genome::Machoire { taille: 0.6 });
    g.regime = 0.9;
    g
}

#[test]
fn une_population_de_depart_place_les_clones_de_chaque_genome_dans_l_ordre() {
    let mut config = config_creatures(99, TypeCerveau::Hasard);
    config.predation.actif = true;
    let proie = Genome::braitenberg(&config.creatures);
    let predateur = predateur_de_test(&config.creatures);
    let (m, rapport) =
        Monde::nouveau_avec_population(config, vec![(proie.clone(), 4), (predateur.clone(), 2)])
            .unwrap();
    // `creatures.nombre` (99) est ignoré : 4 proies puis 2 prédateurs.
    assert_eq!(rapport.creatures_demandees, 6);
    assert_eq!(rapport.creatures_creees, 6);
    assert_eq!(rapport.energie_manquante, Energie::ZERO);
    let genomes: Vec<&Genome> = m.creatures().iter().map(|c| &c.genome).collect();
    assert_eq!(
        genomes,
        [&proie, &proie, &proie, &proie, &predateur, &predateur]
    );
    for (rang, c) in m.creatures().iter().enumerate() {
        assert_eq!(c.id, rang as Identifiant + 1, "identifiants dans l'ordre");
        assert!(
            matches!(c.pilote, Pilote::Cerveau(_)),
            "pas de pilote hasard"
        );
    }
}

#[test]
fn une_population_de_depart_refuse_un_canal_absent_ou_une_liste_vide() {
    let config = config_creatures(5, TypeCerveau::Braitenberg);
    let proie = Genome::braitenberg(&config.creatures);
    let predateur = predateur_de_test(&config.creatures);
    // Sans prédation, le canal petite créature n'existe pas.
    let erreur =
        Monde::nouveau_avec_population(config.clone(), vec![(proie.clone(), 3), (predateur, 1)])
            .unwrap_err();
    assert!(erreur.to_string().contains("génome 2"), "{erreur}");
    let erreur = Monde::nouveau_avec_population(config.clone(), vec![]).unwrap_err();
    assert!(erreur.to_string().contains("aucune créature"), "{erreur}");
    let erreur = Monde::nouveau_avec_population(config, vec![(proie, 0)]).unwrap_err();
    assert!(erreur.to_string().contains("aucune créature"), "{erreur}");
}

#[test]
fn avec_l_evolution_la_population_de_depart_remplace_les_fondateurs() {
    let mut config = config_evolution_vivante();
    config.predation.actif = true;
    let proie = Genome::braitenberg(&config.creatures);
    let predateur = predateur_de_test(&config.creatures);
    let population = vec![(proie.clone(), 9), (predateur.clone(), 3)];
    let (mut a, _) = Monde::nouveau_avec_population(config.clone(), population.clone()).unwrap();
    let (mut b, _) = Monde::nouveau_avec_population(config.clone(), population).unwrap();
    assert_eq!(a.creatures().len(), 12, "et non population_initiale (10)");
    for c in a.creatures() {
        assert_eq!(c.fondateur, c.id, "chaque clone est son propre fondateur");
        assert_eq!(c.generation, 0);
    }
    assert_eq!(a.creatures()[0].genome, proie);
    assert_eq!(a.creatures()[11].genome, predateur);
    // L'évolution suit son cours, déterministe, cycle fermé.
    let max = Energie::depuis_unites(config.energie_totale_max);
    for _ in 0..3000 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), max);
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert!(
        a.statistiques_evolution().naissances > 0,
        "aucune naissance"
    );
}

/// Monde amorcé pour le plancher des carnivores : 9 proies et 3
/// carnivores de départ, prédation active, plancher des carnivores à
/// `minimum` pendant `jusqu_a` secondes.
fn monde_plancher_carnivores(minimum: u32, jusqu_a: f32) -> Monde {
    let mut config = config_evolution_vivante();
    config.predation.actif = true;
    config.evolution.carnivores_min = minimum;
    config.evolution.plancher_predateurs_jusqu_a = jusqu_a;
    let proie = Genome::braitenberg(&config.creatures);
    let predateur = predateur_de_test(&config.creatures);
    Monde::nouveau_avec_population(config, vec![(proie, 9), (predateur, 3)])
        .unwrap()
        .0
}

fn carnivores(m: &Monde) -> usize {
    m.creatures()
        .iter()
        .filter(|c| c.genome.classe() == Classe::Carnivore)
        .count()
}

#[test]
fn le_plancher_des_carnivores_en_garde_le_nombre_pendant_sa_fenetre() {
    let mut m = monde_plancher_carnivores(5, 20.0);
    // Dès le premier pas : 3 carnivores de départ, 2 réensemencés (le
    // génome du prédateur de départ, l'archive étant vide).
    m.pas();
    assert!(carnivores(&m) >= 5);
    let s = m.statistiques_evolution();
    assert!(s.reensemencements_par_classe[Classe::Carnivore.rang()] >= 2);
    // Pendant toute la fenêtre (20 s = 600 pas), jamais moins de 5.
    while (m.nombre_de_pas() as f32) * m.config.pas_de_temps < 20.0 {
        m.pas();
        assert!(carnivores(&m) >= 5, "pas {}", m.nombre_de_pas());
    }
    // Ensuite, plus de réensemencement de carnivore.
    let avant = m.statistiques_evolution().reensemencements_par_classe[2];
    for _ in 0..600 {
        m.pas();
    }
    assert_eq!(
        m.statistiques_evolution().reensemencements_par_classe[2],
        avant
    );
}

#[test]
fn sans_plancher_des_carnivores_rien_ne_change() {
    // Fenêtre nulle (protocole spontané) : `carnivores_min` ne change
    // rien, pas même un tirage.
    let mut a = monde_plancher_carnivores(0, 0.0);
    let mut c = monde_plancher_carnivores(5, 0.0);
    for _ in 0..1000 {
        a.pas();
        c.pas();
    }
    assert_eq!(a.statistiques_evolution().reensemencements_par_classe[2], 0);
    assert_eq!(a.empreinte(), c.empreinte());
}

#[test]
fn lignee_partagee_depart_partage_le_fondateur_au_depart_et_au_plancher() {
    let mut config = config_evolution_vivante();
    config.predation.actif = true;
    config.evolution.carnivores_min = 5;
    config.evolution.plancher_predateurs_jusqu_a = 20.0;
    config.evolution.lignee_partagee_depart = true;
    let proie = Genome::braitenberg(&config.creatures);
    let predateur = predateur_de_test(&config.creatures);
    let (mut m, _) =
        Monde::nouveau_avec_population(config, vec![(proie, 9), (predateur, 3)]).unwrap();

    // Au départ : les 9 proies partagent le fondateur de la première (id 1),
    // et les 3 carnivores partagent le fondateur du premier carnivore (id 10).
    let fondateur_proies = m.creatures()[0].id;
    let fondateur_carnivores = m.creatures()[9].id;
    assert_ne!(fondateur_proies, fondateur_carnivores);
    for c in &m.creatures()[0..9] {
        assert_eq!(c.fondateur, fondateur_proies);
    }
    for c in &m.creatures()[9..12] {
        assert_eq!(c.fondateur, fondateur_carnivores);
    }

    // Au premier pas : 2 carnivores naissent par réensemencement (plancher 5)
    // et héritent tous du même fondateur carnivore.
    m.pas();
    let carns: Vec<_> = m
        .creatures()
        .iter()
        .filter(|c| c.genome.classe() == Classe::Carnivore)
        .collect();
    assert!(carns.len() >= 5);
    for c in &carns {
        assert_eq!(
            c.fondateur, fondateur_carnivores,
            "un carnivore réensemencé ne doit pas créer une lignée rivale"
        );
    }
}

// ----- Étape 5c : gradient nord-sud de la nourriture -----

/// Part des granules du monde dans chaque tiers de la hauteur :
/// [sud (bas), milieu, nord (haut)].
fn parts_par_tiers(m: &Monde) -> [f32; 3] {
    let hauteur = m.config().hauteur;
    let mut compte = [0u32; 3];
    for g in m.granules() {
        let tiers = ((g.position.y / hauteur) * 3.0).floor().clamp(0.0, 2.0) as usize;
        compte[tiers] += 1;
    }
    let total = m.granules().len() as f32;
    compte.map(|c| c as f32 / total)
}

#[test]
fn avec_un_gradient_la_nourriture_est_plus_dense_au_sud() {
    // 3 000 granules posées au démarrage dans 200 × 200 (environ 6 % de
    // la surface : les chevauchements refusés pèsent peu).
    let config = ConfigMonde {
        gradient_nord_sud: 0.8,
        energie_totale_max: 40_000.0,
        granules_initiales: 3_000,
        ..ConfigMonde::default()
    };
    let m = monde(config);
    assert_eq!(m.granules().len(), 3_000);
    // Théorie : densité moyenne d'un tiers 1 + 2g/3 au sud, 1 au milieu,
    // 1 − 2g/3 au nord, soit 51,1 %, 33,3 % et 15,6 % pour g = 0,8.
    let theorie = [0.511, 0.333, 0.156];
    let parts = parts_par_tiers(&m);
    for (part, attendu) in parts.iter().zip(theorie) {
        assert!((part - attendu).abs() < 0.03, "parts {parts:?}");
    }
}

#[test]
fn sans_gradient_la_nourriture_est_repartie_egalement() {
    let config = ConfigMonde {
        energie_totale_max: 40_000.0,
        granules_initiales: 3_000,
        ..ConfigMonde::default()
    };
    let parts = parts_par_tiers(&monde(config));
    for part in parts {
        assert!((part - 1.0 / 3.0).abs() < 0.03, "parts {parts:?}");
    }
}

#[test]
fn avec_un_gradient_la_repousse_suit_le_gradient_loin_des_murs() {
    // Peu de granules au départ : presque toutes viennent de la repousse.
    let mut m = monde(ConfigMonde {
        gradient_nord_sud: 0.8,
        granules_initiales: 0,
        energie_totale_max: 40_000.0,
        debit_nourriture: 300.0,
        ..ConfigMonde::default()
    });
    for _ in 0..300 {
        m.pas();
    }
    let r = m.config().rayon_granule;
    let granules = m.granules();
    assert!(granules.len() > 2_000, "{} granules", granules.len());
    for (i, a) in granules.iter().enumerate() {
        assert!(a.position.x >= r && a.position.x <= m.config().largeur - r);
        assert!(a.position.y >= r && a.position.y <= m.config().hauteur - r);
        for b in &granules[i + 1..] {
            assert!((a.position - b.position).norme() > 2.0 * r);
        }
    }
    let parts = parts_par_tiers(&m);
    assert!(parts[0] > 0.45 && parts[2] < 0.21, "parts {parts:?}");
}

#[test]
fn avec_un_gradient_le_monde_reste_deterministe_et_ferme() {
    let mut config = config_evolution_vivante();
    config.predation = ConfigPredation {
        actif: true,
        ..ConfigPredation::default()
    };
    let sans_gradient = config.clone();
    config.gradient_nord_sud = 0.8;
    let max = Energie::depuis_unites(8000.0);
    let mut a = monde(config.clone());
    let mut b = monde(config);
    let mut c = monde(sans_gradient);
    for _ in 0..3_000 {
        a.pas();
        b.pas();
        c.pas();
        assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert_ne!(a.empreinte(), c.empreinte());
}
/// Quatre fourrés dans le monde de 80 × 80 des tests (étape 5c, deuxième
/// passage), assez grands pour que beaucoup de tirages tombent dessus.
fn quatre_fourres() -> Vec<Fourre> {
    [[20.0, 20.0], [60.0, 20.0], [20.0, 60.0], [60.0, 60.0]]
        .into_iter()
        .map(|centre| Fourre {
            centre,
            cote: 24.0,
            epaisseur: 2.0,
            passage: 2.3,
        })
        .collect()
}

#[test]
fn avec_des_fourres_rien_ne_nait_dans_un_mur() {
    let mut config = config_evolution_vivante();
    config.gradient_nord_sud = 0.8;
    config.billes_essai = 20;
    config.fourres = quatre_fourres();
    let murs = obstacles_des_fourres(&config.fourres);
    let touche = |p: Vec2, r: f32| murs.iter().any(|m| m.touche_disque(p, r));
    let mut m = monde(config);
    // Créatures et billes de départ : hors des murs.
    assert!(!m.creatures().is_empty());
    for c in m.creatures() {
        assert!(
            !touche(c.corps.position, c.corps.rayon),
            "créature {}",
            c.id
        );
    }
    for b in m.billes() {
        assert!(!touche(b.corps.position, b.corps.rayon), "bille {}", b.id);
    }
    // Granules (départ, repousse, carcasses) : jamais dans un mur.
    for _ in 0..1_000 {
        m.pas();
    }
    let r = m.config().rayon_granule;
    assert!(m.granules().len() > 100);
    for g in m.granules() {
        assert!(!touche(g.position, r), "granule {}", g.id);
    }
    // Les corps restent hors des murs, à l'écrasement près d'une
    // collision entre corps dans le pas.
    for c in m.creatures() {
        assert!(
            !touche(c.corps.position, c.corps.rayon * 0.5),
            "créature {} dans un mur",
            c.id
        );
    }
}

#[test]
fn avec_des_fourres_le_monde_reste_deterministe_et_ferme() {
    let mut config = config_evolution_vivante();
    config.predation = ConfigPredation {
        actif: true,
        ..ConfigPredation::default()
    };
    config.gradient_nord_sud = 0.8;
    let sans_fourre = config.clone();
    config.fourres = quatre_fourres();
    let max = Energie::depuis_unites(8000.0);
    let mut a = monde(config.clone());
    let mut b = monde(config);
    let mut c = monde(sans_fourre);
    for _ in 0..3_000 {
        a.pas();
        b.pas();
        c.pas();
        assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert_ne!(a.empreinte(), c.empreinte());
}

#[test]
fn des_fourres_qui_se_chevauchent_sont_refuses() {
    let mut fourres = quatre_fourres();
    fourres[1].centre = [35.0, 20.0];
    let config = ConfigMonde {
        fourres,
        ..ConfigMonde::default()
    };
    let erreur = config.valider().unwrap_err();
    assert_eq!(erreur.problemes.len(), 1, "{erreur}");
    assert!(erreur.problemes[0].contains("se chevauchent"), "{erreur}");
}

/// Monde vivant avec prédation, évolution et carcasses : de quoi faire
/// jouer tous les compteurs du bilan.
fn config_bilan() -> ConfigMonde {
    let mut config = config_evolution_vivante();
    config.predation = ConfigPredation {
        actif: true,
        proba_ajouter_machoire: 0.5,
        ..ConfigPredation::default()
    };
    config
}

/// Le monde de `config_bilan`, peuplé de 40 proies (rayon 1) et de 10
/// carnivores armés (rayon 1,5, régime 1), avec une petite réserve de
/// départ : il y a vite des morts de faim et des proies tuées.
fn monde_bilan() -> Monde {
    let mut config = config_bilan();
    config.creatures.energie_initiale = 15.0;
    let mut generateur = rng::creer(7);
    let mut proie = Genome::depart(&config.creatures, &mut generateur);
    proie.rayon = 1.0;
    let mut predateur = Genome::depart(&config.creatures, &mut generateur);
    predateur.rayon = 1.5;
    predateur.machoire = Some(crate::genome::Machoire { taille: 0.6 });
    predateur.regime = 1.0;
    Monde::nouveau_avec_population(config, vec![(proie, 40), (predateur, 10)])
        .unwrap()
        .0
}

#[test]
fn le_bilan_d_energie_tombe_juste_au_millieme() {
    let mut m = monde_bilan();
    m.activer_bilans_morts();
    let mut morts = Vec::new();
    for _ in 0..6_000 {
        m.pas();
        for c in m.creatures() {
            assert_eq!(c.bilan.reserve_attendue(), c.energie, "créature {}", c.id);
        }
        morts.extend(m.prendre_bilans_morts());
    }
    // Tous les compteurs ont servi.
    let somme =
        |f: fn(&BilanFinal) -> Energie| morts.iter().map(f).fold(Energie::ZERO, |a, b| a + b);
    let faim = morts.iter().filter(|r| r.fin == Fin::Faim).count();
    let tuees = morts.iter().filter(|r| r.fin == Fin::Tuee).count();
    assert!(
        faim > 0,
        "aucune mort de faim ({} morts, {tuees} tuées)",
        morts.len()
    );
    assert!(
        morts.iter().any(|r| r.fin == Fin::Tuee),
        "aucune proie tuée"
    );
    assert!(somme(|r| r.bilan.gagne_proies) > Energie::ZERO);
    assert!(somme(|r| r.bilan.gagne_plantes) > Energie::ZERO);
    assert!(somme(|r| r.bilan.gagne_carcasses) > Energie::ZERO);
    assert!(somme(|r| r.bilan.perdu_morsures) > Energie::ZERO);
    // Les parents sont souvent encore vivants à la fin.
    assert!(
        m.bilans_vivantes()
            .iter()
            .chain(&morts)
            .any(|r| r.bilan.donne_aux_petits > Energie::ZERO)
    );
    for r in &morts {
        // À la mort, la réserve est vide, et le bilan le dit.
        assert_eq!(r.reserve, Energie::ZERO);
        assert_eq!(
            r.bilan.reserve_attendue(),
            Energie::ZERO,
            "créature {}",
            r.id
        );
        // Le détail des dépenses retrouve le total, aux arrondis près.
        let b = &r.bilan;
        let detail = b.depense_corps
            + b.depense_yeux
            + b.depense_cerveau
            + b.depense_machoire
            + b.depense_deplaceurs;
        let total = b.depense_totale.en_unites();
        assert!(
            (detail - total).abs() <= 1e-3 * (r.age as f64 + 1.0),
            "{detail} ≠ {total}"
        );
        assert!(b.pas_naissance + r.age >= r.pas, "naissance cohérente");
    }
}

#[test]
fn les_bilans_ne_changent_rien_a_la_simulation() {
    let mut a = monde_bilan();
    let mut b = monde_bilan();
    b.activer_bilans_morts();
    for _ in 0..2_000 {
        a.pas();
        b.pas();
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert!(a.prendre_bilans_morts().is_empty(), "pas tenus : vides");
}

// --- Étape 5c : croissance des petits (choix C) ------------------------

/// Monde d'évolution où les petits naissent à moitié de leur taille et
/// deviennent adultes en `duree` secondes.
fn config_croissance(population_initiale: u32, duree: f32) -> ConfigMonde {
    let mut config = config_evolution(population_initiale);
    config.croissance = crate::config::ConfigCroissance {
        fraction_naissance: 0.5,
        duree,
        ..crate::config::ConfigCroissance::default()
    };
    config
}

#[test]
fn un_petit_nait_a_moitie_de_sa_taille_et_grandit_en_ligne_droite() {
    let mut m = monde(config_croissance(1, 1.0));
    let dt = m.config.pas_de_temps;
    rendre_feconde(&mut m, 0);
    let budget = m.energie_totale_exacte();
    m.reproduction();
    assert_eq!(m.creatures.len(), 2);
    let adulte = m.creatures[1].genome.rayon;
    let petit = &m.creatures[1];
    assert!(petit.en_croissance);
    assert_eq!(petit.corps.rayon, adulte * 0.5);
    // Énergie du corps de l'adulte, payée en entier à la naissance.
    assert_eq!(
        petit.energie_corps,
        petit.genome.energie_corps(&m.config.creatures)
    );
    assert_eq!(m.energie_totale_exacte(), budget);

    // À mi-chemin (15 pas de 1/30 s) : trois quarts de la taille adulte.
    m.creatures[1].age = 15;
    m.croissance(dt);
    assert!((m.creatures[1].corps.rayon - adulte * 0.75).abs() < 1e-4);
    assert!(m.creatures[1].en_croissance);

    // Au-delà d'une seconde : adulte, exactement le rayon du gène.
    m.creatures[1].age = 31;
    m.croissance(dt);
    assert_eq!(m.creatures[1].corps.rayon, adulte);
    assert_eq!(m.creatures[1].plan, m.creatures[1].genome.plan());
    assert!(!m.creatures[1].en_croissance);
    assert_eq!(m.energie_totale_exacte(), budget, "aucune énergie ne bouge");
}

#[test]
fn avec_la_croissance_les_creatures_de_depart_et_reensemencees_sont_adultes() {
    let mut m = monde(config_croissance(10, 30.0));
    let adultes = |m: &Monde| {
        m.creatures
            .iter()
            .all(|c| !c.en_croissance && c.corps.rayon == c.genome.rayon)
    };
    assert_eq!(m.creatures.len(), 10);
    assert!(adultes(&m), "créatures de départ");
    m.creatures.clear();
    m.plancher();
    assert!(!m.creatures.is_empty());
    assert!(
        m.creatures
            .iter()
            .all(|c| c.origine == OrigineCreature::Reensemencement)
    );
    assert!(adultes(&m), "créatures réensemencées");
}

#[test]
fn un_juvenile_ne_se_reproduit_pas() {
    let mut m = monde(config_croissance(1, 30.0));
    rendre_feconde(&mut m, 0);
    m.reproduction();
    assert_eq!(m.creatures.len(), 2);
    // Le petit a l'âge et la réserve pour se reproduire, mais il grandit.
    rendre_feconde(&mut m, 1);
    m.creatures[0].energie = Energie::depuis_unites(60.0); // le parent non
    m.reproduction();
    assert_eq!(m.creatures.len(), 2, "le juvénile attend");
    m.creatures[1].en_croissance = false;
    m.reproduction();
    assert_eq!(m.creatures.len(), 3, "adulte, il se reproduit");
}

#[test]
fn un_juvenile_d_une_grosse_espece_se_fait_mordre_tant_qu_il_est_petit() {
    // Mordeur de rayon 1,5 : il mord jusqu'à 1,2. Victime d'un génome de
    // rayon 2 : adulte, elle est trop grosse ; juvénile (1,0), non.
    let position = Vec2::new(102.6, 100.0);
    let (mut m, _, victime) = face_a_face(2.0, position, 1.0);
    let avant = creature(&m, victime).energie;
    m.morsures(0.0333333);
    assert_eq!(
        creature(&m, victime).energie,
        avant,
        "adulte : hors de portée"
    );

    let (mut m, _, victime) = face_a_face(2.0, position, 1.0);
    creature_mut(&mut m, victime).prendre_taille(0.5);
    let total = m.energie_totale_exacte();
    m.morsures(0.0333333);
    assert!(creature(&m, victime).energie < avant, "juvénile : mordu");
    assert_eq!(m.statistiques_predation().morsures, 1);
    assert_eq!(m.energie_totale_exacte(), total);
}

#[test]
fn un_juvenile_tue_est_compte_a_part() {
    let (mut m, _, victime) = face_a_face(2.0, Vec2::new(102.6, 100.0), 1.0);
    let v = creature_mut(&mut m, victime);
    v.prendre_taille(0.5);
    v.en_croissance = true;
    let reste = v.energie - Energie(1);
    v.energie = Energie(1);
    m.reservoir += reste;
    m.morsures(0.0333333);
    m.morts();
    let stats = m.statistiques_predation();
    assert_eq!(stats.morts_tuees, 1);
    assert_eq!(stats.morts_tuees_juveniles, 1);
}

#[test]
fn le_releve_d_une_creature_tuee_nomme_la_classe_et_la_taille_du_tueur() {
    let (mut m, mordeur, victime) = face_a_face(2.0, Vec2::new(102.6, 100.0), 1.0);
    m.activer_bilans_morts();
    let v = creature_mut(&mut m, victime);
    v.prendre_taille(0.5);
    v.en_croissance = true;
    let reste = v.energie - Energie(1);
    v.energie = Energie(1);
    m.reservoir += reste;
    m.morsures(0.0333333);
    m.morts();
    let bilans = m.prendre_bilans_morts();
    assert_eq!(bilans.len(), 1);
    let releve = &bilans[0];
    assert_eq!(releve.fin, Fin::Tuee);
    assert!(releve.juvenile);
    let tueur = releve.tueur.expect("tuée : le tueur est noté");
    let m_mordeur = creature(&m, mordeur);
    assert_eq!(tueur.classe, m_mordeur.genome.classe());
    assert_eq!(tueur.classe, Classe::Carnivore);
    assert_eq!(tueur.rayon, 1.5);
    assert!(!tueur.juvenile);
    // Une créature vivante n'a pas de tueur (après le compactage, qui
    // retire la victime, comme à la fin d'un pas).
    m.compacter();
    assert!(m.bilans_vivantes().iter().all(|r| r.tueur.is_none()));
}

#[test]
fn un_juvenile_mange_avec_la_bouche_au_bord_de_son_corps() {
    // Rayon adulte 1,5 ; à 0,4, la bouche est à 0,6 du centre. Une
    // granule en (100,6 ; 100) est dans sa bouche (capture 0,8), mais à
    // 0,9 de celle de l'adulte.
    let manger = |facteur: f32| {
        let mut m = monde_vide();
        let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        creature_mut(&mut m, id).prendre_taille(facteur);
        poser_granule(&mut m, Vec2::new(100.6, 100.0));
        m.repas();
        creature(&m, id).granules_mangees
    };
    assert_eq!(manger(0.4), 1, "juvénile");
    assert_eq!(manger(1.0), 0, "adulte");
}

#[test]
fn avec_la_croissance_le_monde_reste_deterministe_et_ferme() {
    let mut config = config_evolution_vivante();
    config.predation = ConfigPredation {
        actif: true,
        proba_ajouter_machoire: 0.5,
        ..ConfigPredation::default()
    };
    let sans_croissance = config.clone();
    config.croissance = crate::config::ConfigCroissance {
        fraction_naissance: 0.5,
        duree: 30.0,
        ..crate::config::ConfigCroissance::default()
    };
    let max = Energie::depuis_unites(8000.0);
    let mut a = monde(config.clone());
    let mut b = monde(config);
    let mut c = monde(sans_croissance);
    let mut juveniles_vus = 0;
    for _ in 0..3_000 {
        a.pas();
        b.pas();
        c.pas();
        assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
        for cr in a.creatures().iter().filter(|cr| cr.en_croissance) {
            juveniles_vus += 1;
            assert!(cr.corps.rayon < cr.genome.rayon);
            assert!(cr.corps.rayon >= cr.genome.rayon * 0.5);
        }
    }
    assert!(juveniles_vus > 0, "des petits sont nés juvéniles");
    assert_eq!(a.empreinte(), b.empreinte());
    assert_ne!(a.empreinte(), c.empreinte());
}

// --- Reconnaître les siens (étape 5c, choix 2 du 2026-12-10) ---

/// Donne à `id` le fondateur de `parent` : même lignée.
fn meme_lignee_que(m: &mut Monde, id: Identifiant, parent: Identifiant) {
    let fondateur = creature(m, parent).fondateur;
    creature_mut(m, id).fondateur = fondateur;
}

#[test]
fn avec_la_regle_on_ne_mord_pas_sa_lignee_mais_les_autres_oui() {
    let dt = 0.0333333;
    // Mordu ? (règle active, même lignée, régime du mordeur)
    let mordu = |regle: bool, meme: bool, regime: f32| {
        let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), regime);
        m.config.predation.epargner_sa_lignee = regle;
        if meme {
            meme_lignee_que(&mut m, victime, mordeur);
        }
        let total = m.energie_totale_exacte();
        let avant = creature(&m, victime).energie;
        m.morsures(dt);
        assert_eq!(m.energie_totale_exacte(), total);
        let mordu = creature(&m, victime).energie < avant;
        assert_eq!(m.statistiques_predation().morsures, u64::from(mordu));
        mordu
    };
    // Carnivore pur.
    assert!(!mordu(true, true, 1.0), "règle : la lignée est épargnée");
    assert!(
        mordu(true, false, 1.0),
        "règle : une autre lignée est mordue"
    );
    assert!(
        mordu(false, true, 1.0),
        "sans la règle : la lignée est mordue"
    );
    // Herbivore à mâchoire : la règle ne dépend pas de la classe.
    assert!(!mordu(true, true, 0.0));
    assert!(mordu(true, false, 0.0));
}

#[test]
fn avec_la_regle_la_vue_ne_montre_pas_sa_lignee() {
    // (petite créature, danger) vus par l'observateur (rayon 1,5), pour
    // une créature posée droit devant.
    let vu = |rayon: f32, arme: bool, regle: bool, meme: bool| {
        let mut m = monde_vide_predation();
        m.config.predation.epargner_sa_lignee = regle;
        let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, false);
        let autre = poser_corps(&mut m, Vec2::new(108.0, 100.0), rayon, arme);
        if meme {
            meme_lignee_que(&mut m, autre, moi);
        }
        m.percevoir();
        let e = &creature(&m, moi).entrees;
        (e[1] > 0.0, e[2] > 0.0)
    };
    // Un petit : une proie, sauf de sa lignée avec la règle.
    assert_eq!(vu(1.0, false, true, false), (true, false));
    assert_eq!(vu(1.0, false, true, true), (false, false));
    assert_eq!(vu(1.0, false, false, true), (true, false));
    // Un gros armé : un danger, sauf de sa lignée avec la règle.
    assert_eq!(vu(2.0, true, true, false), (false, true));
    assert_eq!(vu(2.0, true, true, true), (false, false));
    assert_eq!(vu(2.0, true, false, true), (false, true));
}

#[test]
fn avec_la_regle_le_releve_ne_compte_pas_sa_lignee_parmi_les_proies() {
    let compter = |regle: bool| {
        let mut m = monde_vide_predation();
        m.config.predation.epargner_sa_lignee = regle;
        let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
        poser_corps(&mut m, Vec2::new(103.0, 100.0), 1.0, false);
        let parent = poser_corps(&mut m, Vec2::new(97.0, 100.0), 1.0, false);
        meme_lignee_que(&mut m, parent, moi);
        let releves = m.bilans_vivantes();
        releves
            .iter()
            .find(|r| r.id == moi)
            .unwrap()
            .proies_a_portee
    };
    assert_eq!(compter(false), 2);
    assert_eq!(compter(true), 1);
}

#[test]
fn le_releve_dit_si_le_tueur_est_de_la_lignee_de_sa_victime() {
    let tueur = |meme: bool| {
        let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
        m.activer_bilans_morts();
        if meme {
            meme_lignee_que(&mut m, victime, mordeur);
        }
        let v = creature_mut(&mut m, victime);
        let reste = v.energie - Energie(1);
        v.energie = Energie(1);
        m.reservoir += reste;
        m.morsures(0.0333333);
        m.morts();
        let bilans = m.prendre_bilans_morts();
        assert_eq!(bilans.len(), 1);
        bilans[0].tueur.expect("tuée : le tueur est noté")
    };
    // Sans la règle, on peut tuer dans sa lignée : c'est ce qu'on mesure.
    assert!(tueur(true).meme_lignee);
    assert!(!tueur(false).meme_lignee);
}

#[test]
fn avec_la_regle_le_monde_reste_deterministe_et_ferme() {
    let mut config = config_evolution_vivante();
    config.predation = ConfigPredation {
        actif: true,
        proba_ajouter_machoire: 0.5,
        ..ConfigPredation::default()
    };
    config.croissance = crate::config::ConfigCroissance {
        fraction_naissance: 0.5,
        duree: 30.0,
        ..crate::config::ConfigCroissance::default()
    };
    let sans_regle = config.clone();
    config.predation.epargner_sa_lignee = true;
    let max = Energie::depuis_unites(8000.0);
    let mut a = monde(config.clone());
    let mut b = monde(config);
    let mut c = monde(sans_regle);
    for _ in 0..3_000 {
        a.pas();
        b.pas();
        c.pas();
        assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert_ne!(a.empreinte(), c.empreinte(), "la règle change le monde");
}

#[test]
fn epargner_sa_lignee_meme_classe_epargne_les_carnivores_mais_mord_les_herbivores() {
    let dt = 0.0333333;
    // Face-à-face entre un carnivore (1.0) et une victime de même lignée :
    // si la victime est herbivore, elle est mordue ; si elle est carnivore, elle est épargnée.
    let mordu = |regime_victime: f32, machoire_victime: bool| {
        let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
        m.config.predation.epargner_sa_lignee_meme_classe = true;
        meme_lignee_que(&mut m, victime, mordeur);
        let v = creature_mut(&mut m, victime);
        v.genome.regime = regime_victime;
        v.genome.machoire = if machoire_victime {
            Some(crate::genome::Machoire { taille: 0.5 })
        } else {
            None
        };
        let avant = v.energie;
        m.morsures(dt);
        creature(&m, victime).energie < avant
    };
    assert!(
        mordu(0.0, false),
        "herbivore de même lignée : mordu (ferme la faille d'immunité)"
    );
    assert!(!mordu(1.0, true), "carnivore de même lignée : épargné");
}

#[test]
fn le_vieillissement_augmente_les_depenses_et_garde_le_cycle_ferme() {
    let mut config = config_evolution_vivante();
    config.croissance = crate::config::ConfigCroissance {
        fraction_naissance: 0.5,
        duree: 30.0,
        cout_proportionnel: true,
    };
    config.vieillissement = crate::config::ConfigVieillissement {
        debut: 10.0,
        periode_metabolisme: 10.0,
        duree_affaiblissement: 20.0,
        force_min: 0.3,
        selon_taille: true,
    };
    let sans_vieillissement = ConfigMonde {
        vieillissement: crate::config::ConfigVieillissement::default(),
        ..config.clone()
    };
    let max = Energie::depuis_unites(config.energie_totale_max);
    let mut a = monde(config.clone());
    let mut b = monde(config);
    let mut c = monde(sans_vieillissement);
    for _ in 0..3_000 {
        a.pas();
        b.pas();
        c.pas();
        assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
    }
    assert_eq!(a.empreinte(), b.empreinte(), "déterministe");
    assert_ne!(a.empreinte(), c.empreinte(), "le vieillissement a un effet");
}

#[test]
fn les_carcasses_pourrissent_et_rendent_leur_energie_au_reservoir() {
    let mut config = ConfigMonde::default();
    config.predation.actif = true;
    config.predation.duree_carcasse = 1.0; // 1 s = 30 pas
    config.debit_nourriture = 0.0;
    config.granules_initiales = 0;
    config.creatures.nombre = 0;
    let max = Energie::depuis_unites(config.energie_totale_max);
    let mut m = monde(config);

    // Pose une plante et une carcasse (énergie prise dans le réservoir).
    m.reservoir -= m.energie_par_granule;
    m.creer_granule(Vec2::new(50.0, 50.0), OrigineGranule::Repousse);
    m.reservoir -= m.energie_par_granule;
    m.creer_granule(Vec2::new(60.0, 60.0), OrigineGranule::Carcasse);
    assert_eq!(m.granules.len(), 2);
    assert_eq!(m.energie_totale_exacte(), max);

    // À mi-vie (15 pas ≈ 0,5 s) : la carcasse est encore là, fraîcheur ≈ 0,5.
    for _ in 0..15 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), max);
    }
    assert_eq!(m.granules.len(), 2);
    let age_s = m.granules[1].age as f32 * m.config.pas_de_temps;
    let fraicheur = m.config.predation.fraicheur_carcasse(age_s);
    assert!((fraicheur - 0.5).abs() < 0.05, "fraîcheur={fraicheur}");

    // Passé 1 s (31 pas au total) : la carcasse a pourri et disparu, la
    // plante est toujours là, et l'énergie totale reste exacte.
    for _ in 0..16 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), max);
    }
    assert_eq!(m.granules.len(), 1);
    assert_eq!(m.granules[0].origine, OrigineGranule::Repousse);
    assert_eq!(m.energie_granules(), m.energie_par_granule);
}

#[test]
fn le_cout_du_froid_penalise_les_petits_au_nord_et_garde_le_cycle_ferme() {
    let mut config = ConfigMonde {
        largeur: 100.0,
        hauteur: 100.0,
        cout_froid_nord: 0.8,
        debit_nourriture: 0.0,
        granules_initiales: 0,
        ..ConfigMonde::default()
    };
    config.creatures.nombre = 0;
    let max = Energie::depuis_unites(config.energie_totale_max);
    let mut m = monde(config);

    // Deux petites créatures (rayon 1,0) : une au sud (y = 5), une au nord (y = 95).
    let sud = poser_corps(&mut m, Vec2::new(50.0, 5.0), 1.0, false);
    let nord_petite = poser_corps(&mut m, Vec2::new(50.0, 95.0), 1.0, false);
    // Une grosse créature (rayon 1,5) au nord (y = 95).
    let nord_grosse = poser_corps(&mut m, Vec2::new(60.0, 95.0), 1.5, false);

    for _ in 0..30 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), max);
    }
    let dep_sud = creature(&m, sud).bilan.depense_totale;
    let dep_nord_petite = creature(&m, nord_petite).bilan.depense_totale;
    let dep_nord_grosse = creature(&m, nord_grosse).bilan.depense_totale;
    assert!(
        dep_nord_petite > dep_sud,
        "au nord, une petite dépense plus qu'au sud ({dep_nord_petite} > {dep_sud})"
    );
    assert!(
        dep_nord_petite > dep_nord_grosse,
        "au nord, avec cout_froid_nord=0.8, une petite (1,0) dépense plus qu'une grosse (1,5) ({dep_nord_petite} > {dep_nord_grosse})"
    );
}

#[test]
fn vie_interieure_faim_peur_fatigue_et_essoufflement() {
    use crate::config::ConfigVieInterieure;
    use crate::genome::{CableGene, EtatInterne};

    // 1. Faim & peur (visuelle + morsure + décroissance) + prédateur au sommet.
    let mut cfg = ConfigMonde {
        granules_initiales: 0,
        debit_nourriture: 0.0,
        predation: ConfigPredation {
            actif: true,
            ..ConfigPredation::default()
        },
        vie_interieure: ConfigVieInterieure {
            actif: true,
            ..ConfigVieInterieure::default()
        },
        ..ConfigMonde::default()
    };
    cfg.creatures.nombre = 0;
    let mut m = monde(cfg);
    let proie = poser_corps(&mut m, Vec2::new(50.0, 50.0), 1.0, false);
    let predateur = poser_corps(&mut m, Vec2::new(56.0, 50.0), 1.8, true);

    let faim_0 = creature(&m, proie).faim;
    for _ in 0..10 {
        m.pas();
    }
    let c_proie = creature(&m, proie);
    let c_pred = creature(&m, predateur);
    assert!(
        c_proie.faim > faim_0,
        "la faim monte quand l'énergie baisse ({} > {faim_0})",
        c_proie.faim
    );
    assert!(
        c_proie.peur > 0.2,
        "la proie voit le prédateur devant elle : peur = {}",
        c_proie.peur
    );
    assert_eq!(
        c_pred.peur, 0.0,
        "le gros prédateur au sommet n'a aucun danger devant lui"
    );
    // Vérifier que les 3 entrées internes sont bien remplies en fin de vecteur `entrees`.
    assert_eq!(c_proie.entrees.len(), 9, "2 yeux × 3 canaux + 3 internes");
    assert_eq!(c_proie.entrees[6], c_proie.faim);
    assert_eq!(c_proie.entrees[7], c_proie.peur);
    assert_eq!(c_proie.entrees[8], c_proie.fatigue);

    // Retirer le prédateur de la vue (le tourner ou l'éloigner) : la peur décroît doucement.
    let peur_avant = c_proie.peur;
    let rang_pred = m.creatures.iter().position(|c| c.id == predateur).unwrap();
    m.creatures[rang_pred].corps.position = Vec2::new(180.0, 180.0);
    m.grille_corps_a_jour = false;
    for _ in 0..30 {
        m.pas();
    }
    let peur_apres = creature(&m, proie).peur;
    assert!(
        peur_apres > 0.0 && peur_apres < peur_avant,
        "la peur décroît doucement sans danger ({peur_apres} < {peur_avant})"
    );

    // 2. Fatigue au sprint (effort = 1.0) vs repos (effort = 0.0) + essoufflement.
    let mut cfg_sprint = ConfigMonde {
        granules_initiales: 0,
        debit_nourriture: 0.0,
        vie_interieure: ConfigVieInterieure {
            actif: true,
            duree_sprint: 2.0,
            duree_repos: 2.0,
            penalite_fatigue: 0.4,
            ..ConfigVieInterieure::default()
        },
        ..ConfigMonde::default()
    };
    cfg_sprint.creatures.nombre = 0;
    let mut ms = monde(cfg_sprint.clone());
    let mut g_sprint = Genome::immobile(&ms.config.creatures);
    g_sprint.biais_sorties = [1.0, 1.0]; // sprint à fond (effort = 1.0)
    // Vérifier aussi qu'un câble depuis RefNeurone::Interne se valide et se compile.
    g_sprint.cables.push(CableGene {
        source: RefNeurone::Interne {
            etat: EtatInterne::Fatigue,
        },
        cible: RefNeurone::Sortie { cote: Cote::Gauche },
        poids: 0.0,
        actif: true,
    });
    assert!(g_sprint.valider().is_ok());
    assert!(ms.ajouter_creature(
        Vec2::new(20.0, 50.0),
        0.0,
        g_sprint,
        false,
        OrigineCreature::Depart
    ));
    let id_s = ms.creatures[0].id;
    for _ in 0..30 {
        ms.pas();
    }
    let v_frais = creature(&ms, id_s).corps.vitesse.norme();
    let fat_1s = creature(&ms, id_s).fatigue;
    assert!(fat_1s > 0.4, "fatigue après 1 s de sprint : {fat_1s}");
    for _ in 0..60 {
        ms.pas();
    }
    let fat_3s = creature(&ms, id_s).fatigue;
    let v_epuise = creature(&ms, id_s).corps.vitesse.norme();
    assert!(
        (fat_3s - 1.0).abs() < 1e-4,
        "fatigue saturée à 1 : {fat_3s}"
    );
    assert!(
        v_epuise < v_frais * 0.85,
        "l'essoufflement réduit la vitesse ({v_epuise} < {v_frais})"
    );
}

#[test]
fn vie_interieure_conserve_l_energie_est_deterministe_et_exporte_ses_etats() {
    use crate::config::ConfigVieInterieure;

    let make = || {
        let mut c = ConfigMonde {
            graine: 77,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 25_000.0,
            debit_nourriture: 25.0,
            granules_initiales: 200,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 30;
        c.evolution.population_min = 12;
        c.evolution.population_max = 120;
        c.evolution.proba_ajouter_cable = 0.5;
        c.predation.actif = true;
        c.vie_interieure = ConfigVieInterieure {
            actif: true,
            ..ConfigVieInterieure::default()
        };
        c
    };

    let mut a = Monde::nouveau(make()).unwrap();
    let mut b = Monde::nouveau(make()).unwrap();
    b.activer_journal();
    let budget = Energie::depuis_unites(25_000.0);

    for _ in 0..300 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }
    assert_eq!(
        a.empreinte(),
        b.empreinte(),
        "déterminisme strict et invariance du journal avec vie intérieure"
    );

    // Vérifier que l'export + import manuel préserve bien [faim, peur, fatigue].
    a.creatures[0].faim = 0.42;
    a.creatures[0].peur = 0.77;
    a.creatures[0].fatigue = 0.33;
    let id_src = a.creatures[0].id;
    let export = a.exporter_creature(id_src, "savane").unwrap();
    assert_eq!(export.etats_internes, Some(vec![0.42, 0.77, 0.33]));
    let id_dst = b.importer_creature_manuelle(&export).unwrap();
    let imp = creature(&b, id_dst);
    assert_eq!((imp.faim, imp.peur, imp.fatigue), (0.42, 0.77, 0.33));
    assert_eq!(b.energie_totale_exacte(), budget);
}

#[test]
fn ctrnn_memoire_persistante_cycles_saisons_et_export() {
    use crate::config::ConfigVieInterieure;
    use crate::genome::{CableGene, NeuroneCache};

    // 1. Un neurone caché CTRNN avec auto-boucle et grand tau (2 s) retient
    //    son état bien après le retour à zéro des entrées, et reste dans [-1, 1].
    let mut cfg = ConfigMonde {
        graine: 12,
        largeur: 100.0,
        hauteur: 100.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        gradient_nord_sud: 0.8,
        periode_saison_nourriture: 120.0,
        vie_interieure: ConfigVieInterieure {
            actif: true,
            memoire_recurrente: true,
            ..ConfigVieInterieure::default()
        },
        ..ConfigMonde::default()
    };
    cfg.creatures.nombre = 0;
    let mut m = monde(cfg);
    let mut g = Genome::immobile(&m.config.creatures);
    let id_cache = g.nouvel_identifiant();
    g.neurones_caches.push(NeuroneCache {
        id: id_cache,
        biais: 0.0,
        tau: 2.0,
    });
    g.cables.push(CableGene {
        source: RefNeurone::Cache { id: id_cache },
        cible: RefNeurone::Cache { id: id_cache },
        poids: 0.8,
        actif: true,
    });
    g.cables.push(CableGene {
        source: RefNeurone::Cache { id: id_cache },
        cible: RefNeurone::Sortie { cote: Cote::Gauche },
        poids: 1.0,
        actif: true,
    });
    assert!(g.valider().is_ok());
    assert!(m.ajouter_creature(
        Vec2::new(50.0, 50.0),
        0.0,
        g,
        false,
        OrigineCreature::Depart
    ));
    let id = m.creatures[0].id;
    // Injecter un souvenir h = 0.8 puis simuler 1 s : doit décroître doucement sans s'effacer.
    m.creatures[0].etats_caches[0] = 0.8;
    for _ in 0..30 {
        m.pas();
    }
    let h_apres = creature(&m, id).etats_caches[0];
    assert!(
        h_apres > 0.3 && h_apres < 0.8,
        "le neurone CTRNN garde sa mémoire sur 1 s (h = {h_apres})"
    );
    // Export & import préservent les états cachés CTRNN.
    let exp = m.exporter_creature(id, "savane").unwrap();
    assert_eq!(exp.etats_caches, Some(vec![h_apres]));
    let id2 = m.importer_creature_manuelle(&exp).unwrap();
    assert_eq!(creature(&m, id2).etats_caches, vec![h_apres]);

    // 2. Saisons rapides + évolution CTRNN : énergie exacte, déterminisme et
    //    invariance du journal, + mutations CTRNN valides.
    let make = || {
        let mut c = ConfigMonde {
            graine: 99,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 25_000.0,
            debit_nourriture: 30.0,
            granules_initiales: 200,
            gradient_nord_sud: 0.8,
            periode_saison_nourriture: 120.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 30;
        c.evolution.population_min = 12;
        c.evolution.population_max = 120;
        c.evolution.proba_ajouter_cable = 0.4;
        c.evolution.proba_inserer_neurone = 0.2;
        c.predation.actif = true;
        c.vie_interieure = ConfigVieInterieure {
            actif: true,
            memoire_recurrente: true,
            ..ConfigVieInterieure::default()
        };
        c
    };
    let mut a = Monde::nouveau(make()).unwrap();
    let mut b = Monde::nouveau(make()).unwrap();
    b.activer_journal();
    let budget = Energie::depuis_unites(25_000.0);
    for _ in 0..300 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }
    assert_eq!(
        a.empreinte(),
        b.empreinte(),
        "CTRNN + saisons rapides : déterministe et invariant au journal"
    );
}

#[test]
fn terrain_et_climat_conservent_l_energie_et_restent_deterministes() {
    use crate::config::ConfigClimat;
    use crate::terrain::{ConfigTerrain, ProfilTerrain};

    let make = || {
        let mut c = ConfigMonde {
            graine: 77,
            largeur: 200.0,
            hauteur: 200.0,
            energie_totale_max: 40_000.0,
            debit_nourriture: 35.0,
            granules_initiales: 250,
            gradient_nord_sud: 0.7,
            periode_saison_nourriture: 180.0,
            terrain: ConfigTerrain {
                actif: true,
                profil: ProfilTerrain::ForetRiviere,
                resolution: 48,
                ..ConfigTerrain::default()
            },
            climat: ConfigClimat {
                duree_jour: 120.0,
                lumiere_nuit_min: 0.20,
                froid_nuit: 0.35,
                cout_vision_nocturne: 0.35,
                amplitude_saison_debit: 0.35,
                ..ConfigClimat::default()
            },
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 40;
        c.evolution.population_min = 12;
        c.evolution.population_max = 150;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c
    };
    let mut a = Monde::nouveau(make()).unwrap();
    let mut b = Monde::nouveau(make()).unwrap();
    let budget = Energie::depuis_unites(40_000.0);
    let terrain = a.terrain().expect("terrain actif").clone();
    // Aucune créature ne démarre dans l'eau.
    assert!(
        a.creatures()
            .iter()
            .all(|cr| !terrain.est_dans_l_eau(cr.corps.position))
    );
    // Aucune granule ne démarre dans l'eau.
    assert!(
        a.granules()
            .iter()
            .all(|g| !terrain.est_dans_l_eau(g.position))
    );

    for _ in 0..300 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }
    assert_eq!(
        a.empreinte(),
        b.empreinte(),
        "terrain + climat déterministe"
    );
    assert!(
        a.creatures()
            .iter()
            .all(|cr| !terrain.est_dans_l_eau(cr.corps.position)),
        "aucune créature terrestre ne doit finir dans l'eau"
    );
}

#[test]
fn flore_conservation_energie_et_apprentissage_deltanet() {
    let make = || {
        let mut c = ConfigMonde {
            graine: 8301,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 30_000.0,
            granules_initiales: 160,
            debit_nourriture: 10.0,
            ..ConfigMonde::default()
        };
        c.creatures.nombre = 16;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.flore.actif = true;
        c.flore.part_fruits = 0.25;
        c.flore.part_toxiques = 0.25;
        c.flore.espece_fruit = 1;
        c.flore.espece_toxique = 2;
        c.flore.cout_toxine = 18.0;
        c
    };
    let mut a = Monde::nouveau(make()).unwrap();
    let mut b = Monde::nouveau(make()).unwrap();
    let budget = Energie::depuis_unites(30_000.0);

    // Les 3 variétés attendues (0 herbe, 1 fruit or, 2 baie pourpre toxique) sont présentes.
    assert!(a.granules().iter().any(|g| g.espece == 0));
    assert!(a.granules().iter().any(|g| g.espece == 1));
    assert!(a.granules().iter().any(|g| g.espece == 2));

    // Donner de la plasticité DeltaNet à la moitié des créatures.
    for (i, cr) in a.creatures.iter_mut().enumerate() {
        if i % 2 == 0 {
            cr.genome.plasticite_delta = 0.85;
        }
    }
    for (i, cr) in b.creatures.iter_mut().enumerate() {
        if i % 2 == 0 {
            cr.genome.plasticite_delta = 0.85;
        }
    }

    for _ in 0..300 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }
    assert_eq!(
        a.empreinte(),
        b.empreinte(),
        "flore + DeltaNet doit être 100 % déterministe"
    );

    // Vérifier l'apprentissage en un coup et la sérialisation d'une mémoire non vide.
    let cr = &mut a.creatures[0];
    cr.genome.plasticite_delta = 0.90;
    cr.memoire_delta.apprendre_repas(2, -1.0, 0.90, 0.995);
    assert!(cr.memoire_delta.predire_valence(2) <= -0.85);
    let exp = crate::export::CreatureExportee::depuis_creature(cr, "savane".into());
    assert!(exp.memoire_delta.is_some());
    assert!(exp.valider().is_ok());

    let mut accueil = Monde::nouveau(make()).unwrap();
    let id_imp = accueil
        .importer_creature_manuelle(&exp)
        .expect("import avec mémoire DeltaNet");
    let imp = accueil.creatures().iter().find(|c| c.id == id_imp).unwrap();
    assert_eq!(imp.memoire_delta, cr.memoire_delta);
    assert_eq!(accueil.energie_totale_exacte(), budget);
}

#[test]
fn carapace_reduit_degats_morsure_et_meute_la_perce_en_conservant_energie() {
    let make_monde = |carapace: f32, nb_predateurs: u32| {
        let mut c = ConfigMonde {
            graine: 8310,
            largeur: 60.0,
            hauteur: 60.0,
            energie_totale_max: 20_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.predation.actif = true;
        c.predation.force_morsure = 60.0;
        c.predation.portee_machoire = 2.0;
        c.social.actif = true;
        c.social.reduction_degats_carapace = 0.75;
        c.social.surcout_masse_carapace = 1.0;
        c.social.rayon_meute = 14.0;
        c.social.bonus_meute = 0.75;

        let mut g_proie = Genome::immobile(&c.creatures);
        g_proie.rayon = 1.0;
        g_proie.carapace = carapace;
        let mut g_pred = Genome::immobile(&c.creatures);
        g_pred.rayon = 1.5;
        g_pred.machoire = Some(crate::genome::Machoire { taille: 1.0 });
        g_pred.regime = 1.0;

        let (mut monde, _) =
            Monde::nouveau_avec_population(c, vec![(g_proie, 1), (g_pred, nb_predateurs)]).unwrap();
        // Placer la proie au centre et les prédateurs juste à portée de mâchoire.
        monde.creatures[0].corps.position = Vec2::new(30.0, 30.0);
        monde.creatures[0].corps.orientation = 0.0;
        // Prédateur 1 juste à gauche face à la proie.
        monde.creatures[1].corps.position = Vec2::new(27.3, 30.0);
        monde.creatures[1].corps.orientation = 0.0;
        if nb_predateurs >= 2 {
            // Prédateur 2 présent en soutien dans `rayon_meute`, mais hors portée de morsure directe
            // pour isoler strictement l'effet tenaille sur les dégâts du prédateur 1.
            monde.creatures[2].corps.position = Vec2::new(36.0, 30.0);
            monde.creatures[2].corps.orientation = std::f32::consts::PI;
        }
        monde.grille_corps_a_jour = false;
        monde
    };

    let mut m_nu = make_monde(0.0, 1);
    let mut m_blinde_solo = make_monde(1.0, 1);
    let mut m_blinde_meute = make_monde(1.0, 2);
    let budget = Energie::depuis_unites(20_000.0);

    // Masse doublée à carapace = 1.0.
    assert!(
        (m_blinde_solo.creatures[0].corps.masse - 2.0 * m_nu.creatures[0].corps.masse).abs() < 1e-4
    );

    m_nu.pas();
    m_blinde_solo.pas();
    m_blinde_meute.pas();

    assert_eq!(m_nu.energie_totale_exacte(), budget);
    assert_eq!(m_blinde_solo.energie_totale_exacte(), budget);
    assert_eq!(m_blinde_meute.energie_totale_exacte(), budget);

    let degats_nu = m_nu.creatures[0].bilan.perdu_morsures.milliemes();
    let degats_solo = m_blinde_solo.creatures[0].bilan.perdu_morsures.milliemes();
    let degats_meute = m_blinde_meute.creatures[0].bilan.perdu_morsures.milliemes();
    assert!(degats_nu > 0, "la morsure doit infliger des dégâts");
    assert!(
        degats_solo * 3 < degats_nu,
        "la carapace 1.0 doit réduire les dégâts d'environ 75 % (nu={degats_nu}, solo={degats_solo})"
    );
    assert!(
        degats_meute > degats_solo * 2,
        "un allié de meute proche doit réduire l'efficacité de la carapace (solo={degats_solo}, meute={degats_meute})"
    );
}

#[test]
fn canal_allie_cri_acoustique_conservation_energie_et_determinisme() {
    let make = || {
        let mut c = ConfigMonde {
            graine: 8311,
            largeur: 120.0,
            hauteur: 120.0,
            energie_totale_max: 25_000.0,
            granules_initiales: 40,
            debit_nourriture: 4.0,
            ..ConfigMonde::default()
        };
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.social.actif = true;
        c.social.portee_cri = 45.0;
        c.social.poids_presence_allie = 0.35;
        c.social.cout_cri = 0.20;

        let mut g_ecoute = Genome::immobile(&c.creatures);
        // Câbler le canal Allie (3) des deux yeux vers les déplaceurs pour qu'il soit lu.
        g_ecoute.cables.push(crate::genome::CableGene {
            source: RefNeurone::Entree {
                paire: 1,
                cote: Cote::Gauche,
                canal: 3,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.0,
            actif: true,
        });
        g_ecoute.cables.push(crate::genome::CableGene {
            source: RefNeurone::Entree {
                paire: 1,
                cote: Cote::Droite,
                canal: 3,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.0,
            actif: true,
        });

        let mut g_crieur = Genome::immobile(&c.creatures);
        g_crieur.biais_cri = 1.0; // crie à plein volume (1.0)

        let (mut monde, _) =
            Monde::nouveau_avec_population(c, vec![(g_ecoute, 1), (g_crieur, 1)]).unwrap();
        // Placer le crieur à 30 u devant l'écouteur : au-delà de la vue directe (15 u),
        // mais dans `portee_cri` (45 u) !
        monde.creatures[0].corps.position = Vec2::new(20.0, 60.0);
        monde.creatures[0].corps.orientation = 0.0;
        monde.creatures[1].corps.position = Vec2::new(50.0, 60.0);
        monde.creatures[1].corps.orientation = 0.0;
        monde.grille_corps_a_jour = false;
        monde
    };

    let mut a = make();
    let mut b = make();
    let budget = Energie::depuis_unites(25_000.0);

    // Pas 1 : le crieur active son cri = 1.0. Pas 2 : l'écouteur entend le cri à 30 u !
    a.pas();
    b.pas();
    assert!((a.creatures[1].cri - 1.0).abs() < 1e-6);
    assert_eq!(a.creatures[0].cri, 0.0);
    a.pas();
    b.pas();

    let nombre_canaux = a.config().nombre_canaux();
    assert_eq!(nombre_canaux, 4);
    let allie_g = a.creatures[0].entrees[crate::perception::numero_entree(0, 3, nombre_canaux)];
    let allie_d = a.creatures[0].entrees[crate::perception::numero_entree(1, 3, nombre_canaux)];
    assert!(
        allie_g > 0.1 && allie_d > 0.1,
        "le cri à 30 u doit être perçu sur le canal Allie au-delà de la vue directe (g={allie_g}, d={allie_d})"
    );

    for _ in 0..120 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }
    assert_eq!(
        a.empreinte(),
        b.empreinte(),
        "le mode social (carapace + canal allié + cri) doit être 100 % déterministe"
    );
}

#[test]
fn vie_aquatique_terrestre_amphibie_aquatique_algues_et_determinisme() {
    let make = || {
        let mut c = ConfigMonde {
            graine: 8320,
            largeur: 200.0,
            hauteur: 200.0,
            energie_totale_max: 40_000.0,
            granules_initiales: 200,
            debit_nourriture: 12.0,
            ..ConfigMonde::default()
        };
        c.terrain.actif = true;
        c.terrain.profil = crate::terrain::ProfilTerrain::SavaneLac;
        c.terrain.resolution = 32;
        c.terrain.vie_aquatique = true;
        c.terrain.fertilite_aquatique = 0.90;

        let mut g_ter = Genome::braitenberg(&c.creatures);
        g_ter.aquatique = 0.0;
        let mut g_amp = Genome::braitenberg(&c.creatures);
        g_amp.aquatique = 0.5;
        let mut g_aqu = Genome::braitenberg(&c.creatures);
        g_aqu.aquatique = 1.0;

        Monde::nouveau_avec_population(c, vec![(g_ter, 4), (g_amp, 4), (g_aqu, 4)])
            .unwrap()
            .0
    };

    let mut a = make();
    let mut b = make();
    let budget = Energie::depuis_unites(40_000.0);

    // Des algues (granules sous le niveau de l'eau) doivent apparaître dans le lac.
    let terrain = a.terrain().unwrap().clone();
    assert!(
        a.granules()
            .iter()
            .any(|g| terrain.est_dans_l_eau(g.position)),
        "la vie aquatique doit faire pousser des algues dans le lac"
    );
    // Vérifier le compromis de propulsion terre vs eau.
    let pos_eau = a
        .creatures()
        .iter()
        .find(|cr| cr.genome.aquatique > 0.8)
        .unwrap()
        .corps
        .position;
    assert!(
        terrain.est_dans_l_eau(pos_eau),
        "une créature aquatique pure doit naître dans l'eau"
    );
    assert!(
        terrain.facteur_propulsion(pos_eau, 0.0, 1.0)
            > terrain.facteur_propulsion(pos_eau, 0.0, 0.5),
        "un aquatique pur nage plus vite qu'un amphibie dans l'eau"
    );

    for _ in 0..180 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }

    // Chaque créature reste dans son milieu autorisé.
    for cr in a.creatures() {
        if cr.genome.aquatique < 0.25 {
            assert!(
                !terrain.est_dans_l_eau(cr.corps.position),
                "un terrestre pur ne doit jamais finir dans l'eau"
            );
        } else if cr.genome.aquatique > 0.75 {
            assert!(
                terrain.est_dans_l_eau(cr.corps.position),
                "un aquatique pur doit rester dans l'eau"
            );
        }
    }
    assert_eq!(
        a.empreinte(),
        b.empreinte(),
        "la vie aquatique doit être 100 % déterministe"
    );
}

#[test]
fn vol_3d_decollage_immunite_sol_conservation_energie_et_determinisme() {
    let make = || {
        let mut c = ConfigMonde {
            graine: 9001,
            largeur: 120.0,
            hauteur: 120.0,
            energie_totale_max: 30_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.predation.actif = true;
        c.predation.force_morsure = 60.0;
        c.predation.portee_machoire = 2.5;
        c.terrain.actif = true;
        c.terrain.profil = crate::terrain::ProfilTerrain::SavaneLac;
        c.terrain.resolution = 24;
        c.vol.actif = true;

        let mut g_oiseau = Genome::immobile(&c.creatures);
        g_oiseau.rayon = 1.0;
        g_oiseau.vol = 0.90;
        g_oiseau.biais_sorties = [0.8, 0.8]; // vole activement

        let mut g_pred = Genome::immobile(&c.creatures);
        g_pred.rayon = 1.5;
        g_pred.machoire = Some(crate::genome::Machoire { taille: 1.0 });
        g_pred.regime = 1.0;
        g_pred.vol = 0.0; // prédateur terrestre au sol

        let (mut monde, _) =
            Monde::nouveau_avec_population(c, vec![(g_oiseau, 1), (g_pred, 1)]).unwrap();
        monde.creatures[0].corps.position = Vec2::new(60.0, 60.0);
        monde.creatures[0].corps.orientation = 0.0;
        monde.creatures[0].hauteur_vol = 8.0; // déjà en vol
        monde.creatures[1].corps.position = Vec2::new(58.0, 60.0);
        monde.creatures[1].corps.orientation = 0.0;
        monde.grille_corps_a_jour = false;
        monde
    };

    let mut a = make();
    let mut b = make();
    let budget = Energie::depuis_unites(30_000.0);

    for _ in 0..90 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }

    // L'oiseau en altitude reste hors d'atteinte du prédateur au sol et vole haut.
    assert!(
        a.creatures[0].hauteur_vol > 5.0,
        "l'oiseau doit maintenir son altitude de vol ({})",
        a.creatures[0].hauteur_vol
    );
    assert_eq!(
        a.creatures[0].bilan.perdu_morsures,
        Energie::ZERO,
        "un prédateur terrestre ne doit pas pouvoir mordre un oiseau en altitude"
    );
    assert_eq!(
        a.empreinte(),
        b.empreinte(),
        "le vol 3D doit être 100 % déterministe"
    );
}

#[test]
fn oiseau_se_fatigue_en_vol_et_doit_se_poser_pour_se_reposer() {
    let mut c = ConfigMonde {
        graine: 902,
        largeur: 160.0,
        hauteur: 160.0,
        energie_totale_max: 40_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.vie_interieure.actif = true;
    c.vie_interieure.duree_sprint = 10.0;
    c.vie_interieure.duree_repos = 6.0;
    c.vol.actif = true;

    let mut g_oiseau = Genome::immobile(&c.creatures);
    g_oiseau.rayon = 1.0;
    g_oiseau.vol = 0.90;
    g_oiseau.biais_sorties = [0.45, 0.45]; // effort modéré (< seuil 0,5) mais en vol !

    let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g_oiseau, 1)]).unwrap();
    monde.creatures[0].corps.position = Vec2::new(80.0, 80.0);
    monde.creatures[0].hauteur_vol = 10.0;
    let diff = Energie::depuis_unites(200.0) - monde.creatures[0].energie;
    monde.creatures[0].energie = Energie::depuis_unites(200.0);
    monde.ajuster_reservoir(Energie(-diff.milliemes()));

    let mut a_atterri = false;
    for _ in 0..900 {
        // 30 s simulées : la fatigue de vol doit forcer l'atterrissage.
        monde.pas();
        if monde.creatures[0].hauteur_vol <= 0.5 {
            a_atterri = true;
            break;
        }
    }
    assert!(
        a_atterri,
        "un oiseau en vol continu doit accumuler de la fatigue et finir par se poser (fatigue={}, h={})",
        monde.creatures[0].fatigue, monde.creatures[0].hauteur_vol
    );
}

#[test]
fn oiseau_ne_peut_pas_brouter_les_algues_immergees() {
    let mut c = ConfigMonde {
        graine: 903,
        largeur: 120.0,
        hauteur: 120.0,
        energie_totale_max: 30_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.terrain.actif = true;
    c.terrain.profil = crate::terrain::ProfilTerrain::SavaneLac;
    c.terrain.resolution = 24;
    c.terrain.vie_aquatique = true;
    c.vol.actif = true;

    let mut g_oiseau = Genome::immobile(&c.creatures);
    g_oiseau.rayon = 1.0;
    g_oiseau.vol = 0.85;
    g_oiseau.aquatique = 0.50;

    let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g_oiseau, 1)]).unwrap();
    // Trouver un point immergé dans le lac de savane.
    let terrain = monde.terrain.as_ref().unwrap();
    let mut pos_eau = None;
    for ix in 1..24 {
        for iy in 1..24 {
            let p = Vec2::new(ix as f32 * 5.0, iy as f32 * 5.0);
            if terrain.est_dans_l_eau(p) {
                pos_eau = Some(p);
                break;
            }
        }
        if pos_eau.is_some() {
            break;
        }
    }
    let pos_eau = pos_eau.expect("le lac de savane doit contenir de l'eau");
    monde.creatures[0].corps.position = pos_eau;
    monde.creatures[0].hauteur_vol = 0.0;
    monde.granules.push(Granule {
        id: 9999,
        position: pos_eau,
        energie: Energie::depuis_unites(10.0),
        origine: OrigineGranule::Depart,
        espece: 0,
        age: 0,
        retiree: false,
    });
    let r_g = monde.config.rayon_granule;
    monde.grille_granules.inserer(9999, pos_eau, r_g);
    monde.ajuster_reservoir(Energie::depuis_unites(-10.0));

    monde.pas();
    assert_eq!(
        monde.granules.len(),
        1,
        "un oiseau ne doit pas pouvoir manger une algue immergée"
    );
}

#[test]
fn reproduction_sexuee_conserve_l_energie_et_partage_le_cout() {
    let mut c = ConfigMonde {
        graine: 101,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 10_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.creatures.energie_initiale = 30.0;
    c.creatures.energie_max = 200.0;
    c.creatures.energie_corps = 15.0;
    c.evolution.actif = true;
    c.evolution.seuil_reproduction = 80.0;
    c.evolution.age_min_reproduction = 0.0;
    c.evolution.cout_reproduction = 10.0;
    c.evolution.population_min = 0;
    c.evolution.population_max = 20;
    c.reproduction.actif = true;
    c.reproduction.rayon_accouplement = 15.0;
    c.reproduction.seuil_energie_partenaire = 60.0;
    c.reproduction.part_cout_parent_b = 0.5;
    c.reproduction.repli_asexue_seuil_pop = 0;

    let g = Genome::immobile(&c.creatures);
    let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g, 2)]).unwrap();
    let energie_totale_avant = monde.energie_totale_exacte();
    // Place les deux adultes côte à côte avec une réserve suffisante.
    let bonus = Energie::depuis_unites(80.0);
    monde.creatures[0].corps.position = Vec2::new(40.0, 40.0);
    monde.creatures[1].corps.position = Vec2::new(44.0, 40.0);
    monde.creatures[0].energie += bonus;
    monde.creatures[1].energie += bonus;
    monde.ajuster_reservoir(Energie(-2 * bonus.milliemes()));

    assert_eq!(monde.nombre_especes(), 1);
    assert_eq!(monde.creatures[0].espece_id, 1);
    assert_eq!(monde.creatures[1].espece_id, 1);

    monde.pas();

    assert_eq!(
        monde.creatures.len(),
        3,
        "les deux partenaires compatibles doivent produire un petit"
    );
    assert_eq!(
        monde.creatures[0].descendants, 1,
        "parent A crédité d'un descendant"
    );
    assert_eq!(
        monde.creatures[1].descendants, 1,
        "parent B crédité d'un descendant"
    );
    assert_eq!(
        monde.energie_totale_exacte(),
        energie_totale_avant,
        "la reproduction sexuée doit conserver l'énergie totale au millième près"
    );
}

#[test]
fn deux_especes_incompatibles_ne_peuvent_pas_s_accoupler() {
    let mut c = ConfigMonde {
        graine: 102,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 10_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.creatures.energie_initiale = 30.0;
    c.creatures.energie_max = 200.0;
    c.evolution.actif = true;
    c.evolution.seuil_reproduction = 80.0;
    c.evolution.age_min_reproduction = 0.0;
    c.evolution.population_min = 0;
    c.predation.actif = true;
    c.reproduction.actif = true;
    c.reproduction.rayon_accouplement = 15.0;
    c.reproduction.seuil_energie_partenaire = 60.0;
    c.reproduction.repli_asexue_seuil_pop = 0;

    let g_herb = Genome::immobile(&c.creatures);
    let mut g_carn = g_herb.clone();
    g_carn.regime = 1.0;

    let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g_herb, 1), (g_carn, 1)]).unwrap();
    let bonus = Energie::depuis_unites(80.0);
    monde.creatures[0].corps.position = Vec2::new(40.0, 40.0);
    monde.creatures[1].corps.position = Vec2::new(43.0, 40.0);
    monde.creatures[0].energie += bonus;
    monde.creatures[1].energie += bonus;
    monde.ajuster_reservoir(Energie(-2 * bonus.milliemes()));

    assert_eq!(monde.nombre_especes(), 2);
    assert_ne!(monde.creatures[0].espece_id, monde.creatures[1].espece_id);

    monde.pas();

    assert_eq!(
        monde.creatures.len(),
        2,
        "un herbivore et un carnivore d'espèces différentes ne doivent pas s'accoupler"
    );
}

#[test]
fn reproduction_sexuee_est_strictement_deterministe() {
    let construire = || {
        let mut c = ConfigMonde {
            graine: 777,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 12_000.0,
            granules_initiales: 120,
            debit_nourriture: 8.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 24;
        c.evolution.population_min = 6;
        c.reproduction.actif = true;
        let mut m = Monde::nouveau(c).unwrap();
        for _ in 0..300 {
            m.pas();
        }
        m.empreinte()
    };
    assert_eq!(construire(), construire());
}

#[test]
fn camouflage_reduit_la_detection_visuelle_et_amplifie_l_embuscade() {
    let mut c = ConfigMonde {
        graine: 201,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 10_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.predation.actif = true;
    c.cognition.actif = true;

    let mut g_obs = Genome::immobile(&c.creatures);
    g_obs.regime = 1.0;
    g_obs.machoire = Some(crate::genome::Machoire { taille: 1.0 });
    g_obs.rayon = 1.8;
    g_obs.paires_yeux[0].angle = 0.0;

    let mut g_proie_vis = Genome::immobile(&c.creatures);
    g_proie_vis.rayon = 1.0;
    g_proie_vis.camouflage = 0.0;

    let mut g_proie_cam = g_proie_vis.clone();
    g_proie_cam.camouflage = 1.0;

    let (mut m_vis, _) =
        Monde::nouveau_avec_population(c.clone(), vec![(g_obs.clone(), 1), (g_proie_vis, 1)])
            .unwrap();
    let (mut m_cam, _) =
        Monde::nouveau_avec_population(c, vec![(g_obs, 1), (g_proie_cam, 1)]).unwrap();

    for m in [&mut m_vis, &mut m_cam] {
        m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
        m.creatures[0].corps.orientation = 0.0;
        m.creatures[1].corps.position = Vec2::new(48.0, 40.0);
        m.reconstruire_grille_corps();
        m.percevoir_interne(true);
    }
    // Canal proie = canal 1 sur les yeux gauche (idx 1) et droit (idx 4).
    let vis_normale = m_vis.creatures[0].entrees[1].max(m_vis.creatures[0].entrees[4]);
    let vis_camouflee = m_cam.creatures[0].entrees[1].max(m_cam.creatures[0].entrees[4]);
    assert!(vis_normale > 0.3, "proie visible doit être détectée");
    assert!(
        vis_camouflee < vis_normale * 0.4,
        "proie camouflée immobile doit être bien moins visible ({vis_camouflee} vs {vis_normale})"
    );
}

#[test]
fn apprentissage_social_deltanet_transmet_l_aversion_aux_allies_proches() {
    let mut c = ConfigMonde {
        graine: 202,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 10_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.flore.actif = true;
    c.flore.espece_toxique = 2;
    c.cognition.actif = true;
    c.cognition.rayon_apprentissage_social = 16.0;
    c.cognition.taux_apprentissage_social = 0.5;

    let mut g = Genome::immobile(&c.creatures);
    g.plasticite_delta = 1.0;

    let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g, 2)]).unwrap();
    // Mangeur à (40, 40) et allié observateur à (48, 40) (distance 8 <= 16).
    monde.creatures[0].corps.position = Vec2::new(40.0, 40.0);
    monde.creatures[1].corps.position = Vec2::new(48.0, 40.0);
    monde.reconstruire_grille_corps();

    // Pose une baie toxique (espèce 2) sur la bouche du mangeur.
    let bouche = monde.creatures[0].vers_monde(
        monde.creatures[0]
            .plan
            .organes_de_type(TypeOrgane::Bouche)
            .next()
            .unwrap()
            .position,
    );
    monde.granules.push(Granule {
        id: 9999,
        position: bouche,
        energie: Energie::depuis_unites(10.0),
        origine: OrigineGranule::Depart,
        espece: 2,
        age: 0,
        retiree: false,
    });
    let r_g = monde.config.rayon_granule;
    monde.grille_granules.inserer(9999, bouche, r_g);
    monde.ajuster_reservoir(Energie::depuis_unites(-10.0));

    assert_eq!(monde.creatures[1].memoire_delta.predire_valence(2), 0.0);
    monde.pas();
    assert!(
        monde.creatures[0].memoire_delta.predire_valence(2) < -0.3,
        "le mangeur apprend directement la toxicité"
    );
    assert!(
        monde.creatures[1].memoire_delta.predire_valence(2) < -0.1,
        "l'allié proche doit apprendre socialement la toxicité sans avoir mangé"
    );
}

#[test]
fn cognition_10b_conserve_l_energie_et_est_strictement_deterministe() {
    let lancer = || {
        let mut c = ConfigMonde {
            graine: 1088,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 12_000.0,
            granules_initiales: 120,
            debit_nourriture: 8.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 24;
        c.evolution.population_min = 6;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c.flore.actif = true;
        c.reproduction.actif = true;
        c.cognition.actif = true;
        let mut m = Monde::nouveau(c).unwrap();
        let budget = m.energie_totale_exacte();
        for _ in 0..300 {
            m.pas();
        }
        assert_eq!(m.energie_totale_exacte(), budget);
        m.empreinte()
    };
    assert_eq!(lancer(), lancer());
}

#[test]
fn venin_offensif_et_defensif_empoisonne_et_conserve_l_energie() {
    let mut c = ConfigMonde {
        graine: 301,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 10_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.predation.actif = true;
    c.ecologie.actif = true;
    c.ecologie.nombre_essaims = 0;

    let mut g_carn = Genome::immobile(&c.creatures);
    g_carn.regime = 1.0;
    g_carn.machoire = Some(crate::genome::Machoire { taille: 1.0 });
    g_carn.rayon = 1.8;
    g_carn.venin = 1.0;

    let mut g_proie = Genome::immobile(&c.creatures);
    g_proie.rayon = 1.0;
    g_proie.venin = 0.8;

    let (mut m, _) = Monde::nouveau_avec_population(c, vec![(g_carn, 1), (g_proie, 1)]).unwrap();
    let budget = m.energie_totale_exacte();
    m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
    m.creatures[0].corps.orientation = 0.0;
    m.creatures[1].corps.position = Vec2::new(42.5, 40.0);

    m.pas();
    assert!(
        m.creatures[1].empoisonnement > 0.3,
        "la proie mordue doit être empoisonnée par le venin du prédateur"
    );
    assert!(
        m.creatures[0].empoisonnement > 0.15,
        "le prédateur doit subir la défense chimique d'une proie venimeuse"
    );
    assert_eq!(m.energie_totale_exacte(), budget);
}

#[test]
fn ecologie_10c_conserve_l_energie_et_est_deterministe() {
    let lancer = || {
        let mut c = ConfigMonde {
            graine: 1099,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 12_000.0,
            granules_initiales: 120,
            debit_nourriture: 8.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 24;
        c.evolution.population_min = 6;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c.flore.actif = true;
        c.reproduction.actif = true;
        c.cognition.actif = true;
        c.ecologie.actif = true;
        let mut m = Monde::nouveau(c).unwrap();
        let budget = m.energie_totale_exacte();
        for _ in 0..300 {
            m.pas();
        }
        assert_eq!(m.energie_totale_exacte(), budget);
        m.empreinte()
    };
    assert_eq!(lancer(), lancer());
}

#[test]
fn reproduction_sexuee_mute_camouflage_et_venin() {
    let mut c = ConfigMonde {
        graine: 2026,
        largeur: 100.0,
        hauteur: 100.0,
        energie_totale_max: 20_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.evolution.actif = true;
    c.evolution.seuil_reproduction = 80.0;
    c.evolution.age_min_reproduction = 0.0;
    c.evolution.reserve_apres_naissance = 5.0;
    c.reproduction.actif = true;
    c.reproduction.rayon_accouplement = 20.0;
    c.reproduction.seuil_energie_partenaire = 40.0;
    c.reproduction.repli_asexue_seuil_pop = 0;
    c.cognition.actif = true;
    c.cognition.proba_perturber_camouflage = 1.0;
    c.cognition.ecart_type_camouflage = 0.25;
    c.ecologie.actif = true;
    c.ecologie.proba_perturber_venin = 1.0;
    c.ecologie.ecart_type_venin = 0.25;

    let g = Genome::immobile(&c.creatures);
    let (mut m, _) = Monde::nouveau_avec_population(c, vec![(g, 20)]).unwrap();
    for (idx, cr) in m.creatures.iter_mut().enumerate() {
        cr.corps.position = Vec2::new(50.0 + (idx % 2) as f32 * 2.0, 50.0 + (idx / 2) as f32 * 0.5);
        cr.energie = Energie::depuis_unites(150.0);
    }
    m.grille_corps_a_jour = false;
    m.reproduction();

    assert!(m.creatures.len() > 20, "des petits sexués doivent naître");
    let nouveaux = &m.creatures[20..];
    assert!(
        nouveaux.iter().any(|cr| cr.genome.camouflage > 0.0),
        "camouflage doit muter en reproduction sexuée"
    );
    assert!(
        nouveaux.iter().any(|cr| cr.genome.venin > 0.0),
        "venin doit muter en reproduction sexuée"
    );
}

#[test]
fn repli_asexue_par_espece_protege_espece_rare_contre_effet_allee() {
    let mut c = ConfigMonde {
        graine: 2027,
        largeur: 200.0,
        hauteur: 200.0,
        energie_totale_max: 40_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.evolution.actif = true;
    c.evolution.seuil_reproduction = 80.0;
    c.evolution.age_min_reproduction = 0.0;
    c.evolution.reserve_apres_naissance = 5.0;
    c.predation.actif = true;
    c.reproduction.actif = true;
    c.reproduction.rayon_accouplement = 5.0;
    c.reproduction.repli_asexue_seuil_pop = 3;
    c.reproduction.proba_repli_asexue = 1.0;

    let g_herb = Genome::immobile(&c.creatures);
    let mut g_carn = Genome::immobile(&c.creatures);
    g_carn.regime = 1.0;
    g_carn.machoire = Some(crate::genome::Machoire { taille: 1.0 });

    // 10 herbivores dispersés (> seuil 3) + 1 carnivore isolé (<= seuil 3) :
    // population totale = 11 > 3, seul le carnivore isolé doit utiliser le repli.
    let (mut m, _) = Monde::nouveau_avec_population(c, vec![(g_herb, 10), (g_carn, 1)]).unwrap();
    for (idx, cr) in m.creatures.iter_mut().enumerate() {
        cr.corps.position = Vec2::new(15.0 + idx as f32 * 16.0, 100.0);
        cr.energie = Energie::depuis_unites(150.0);
    }
    let budget = m.energie_totale_exacte();
    m.grille_corps_a_jour = false;
    m.reproduction();

    let nb_herb = m
        .creatures
        .iter()
        .filter(|cr| cr.genome.classe() == Classe::Herbivore)
        .count();
    let nb_carn = m
        .creatures
        .iter()
        .filter(|cr| cr.genome.classe() == Classe::Carnivore)
        .count();
    assert_eq!(
        nb_herb, 10,
        "l'espèce abondante (10 > 3) ne doit pas se cloner"
    );
    assert_eq!(
        nb_carn, 2,
        "le carnivore isolé (1 <= 3) doit survivre via le repli par espèce"
    );
    assert_eq!(m.energie_totale_exacte(), budget);
}

#[test]
#[ignore]
fn profil_pas_10c() {
    use std::time::Instant;
    let mut cfg = ConfigMonde {
        largeur: 250.0,
        hauteur: 250.0,
        energie_totale_max: 500_000.0,
        debit_nourriture: 200.0,
        granules_initiales: 2800,
        ..Default::default()
    };
    cfg.evolution.actif = true;
    cfg.evolution.population_initiale = 270;
    cfg.evolution.population_max = 3000;
    cfg.predation.actif = true;
    cfg.predation.duree_carcasse = 150.0;
    cfg.vie_interieure.actif = true;
    cfg.vie_interieure.memoire_recurrente = true;
    cfg.social.actif = true;
    cfg.vol.actif = true;
    cfg.reproduction.actif = true;
    cfg.reproduction.rayon_accouplement = 40.0;
    cfg.cognition.actif = true;
    cfg.ecologie.actif = true;
    cfg.ecologie.olfaction_active = true;
    cfg.terrain.actif = true;
    cfg.terrain.vie_aquatique = true;
    cfg.flore.actif = true;

    let h = Genome::braitenberg(&cfg.creatures);
    let c = predateur_de_test(&cfg.creatures);
    let (mut m, _) = Monde::nouveau_avec_population(cfg, vec![(h, 220), (c, 50)]).unwrap();

    for _ in 0..1000 {
        m.pas();
    }
    let pop_debut = m.creatures.len();
    let noms = [
        "1  repousse",
        "1b ecologie (odeurs+essaims)",
        "2+3 percevoir_et_decider",
        "4  appliquer_forces",
        "5+6 integrer_et_contraindre",
        "7  reconstruire_grille_corps",
        "8  collisions_entre_corps",
        "9  repas",
        "9b morsures",
        "10 depenses+croissance",
        "11 morts+carcasses",
        "12 compacter",
        "13 reproduction",
        "14 planchers",
    ];
    let mut acc = [0u128; 14];
    let steps = 2000;
    let dt = m.config.pas_de_temps;
    for _ in 0..steps {
        let mut t = Instant::now();
        m.repousse(dt);
        acc[0] += t.elapsed().as_nanos();
        t = Instant::now();
        if m.config.ecologie.actif {
            m.mettre_a_jour_ecologie(dt);
        }
        acc[1] += t.elapsed().as_nanos();
        t = Instant::now();
        m.percevoir_et_decider(false);
        acc[2] += t.elapsed().as_nanos();
        t = Instant::now();
        m.appliquer_forces();
        acc[3] += t.elapsed().as_nanos();
        t = Instant::now();
        m.integrer_et_contraindre(dt);
        acc[4] += t.elapsed().as_nanos();
        t = Instant::now();
        m.reconstruire_grille_corps();
        acc[5] += t.elapsed().as_nanos();
        t = Instant::now();
        m.collisions_entre_corps();
        acc[6] += t.elapsed().as_nanos();
        t = Instant::now();
        m.repas();
        acc[7] += t.elapsed().as_nanos();
        t = Instant::now();
        if m.config.predation.actif {
            m.morsures(dt);
        }
        acc[8] += t.elapsed().as_nanos();
        t = Instant::now();
        m.depenses(dt);
        if m.config.croissance.active() {
            m.croissance(dt);
        }
        acc[9] += t.elapsed().as_nanos();
        t = Instant::now();
        m.morts();
        if m.config.predation.duree_carcasse > 0.0 {
            m.pourrir_carcasses(dt);
        }
        acc[10] += t.elapsed().as_nanos();
        t = Instant::now();
        m.compacter();
        acc[11] += t.elapsed().as_nanos();
        t = Instant::now();
        if m.config.evolution.actif {
            m.reproduction();
        }
        acc[12] += t.elapsed().as_nanos();
        t = Instant::now();
        if m.config.evolution.actif {
            m.plancher();
            m.plancher_carnivores();
        }
        acc[13] += t.elapsed().as_nanos();
        m.nombre_de_pas += 1;
    }
    let total: u128 = acc.iter().sum();
    println!(
        "Pop debut: {pop_debut} -> fin: {} | {} pas | total: {:.1} ms ({:.1} us/pas)",
        m.creatures.len(),
        steps,
        total as f64 / 1e6,
        total as f64 / (steps as f64 * 1e3)
    );
    for (nom, ns) in noms.iter().zip(acc.iter()) {
        let pct = 100.0 * (*ns as f64) / (total as f64);
        let us = (*ns as f64) / (steps as f64 * 1e3);
        println!("  {nom:<30} : {pct:5.1}%  ({us:7.1} us/pas)");
    }
}

#[test]
fn morsure_active_penalise_la_marche_arriere_et_preserve_le_bond() {
    let mut c = ConfigMonde {
        graine: 301,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 10_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.predation.actif = true;
    c.predation.morsure_active = true;
    c.predation.portee_machoire = 2.0;
    c.predation.force_morsure = 60.0;
    c.cognition.actif = true;
    c.cognition.bonus_embuscade = 0.80;

    let mut g_pred = Genome::immobile(&c.creatures);
    g_pred.rayon = 1.6;
    g_pred.machoire = Some(crate::genome::Machoire { taille: 1.0 });
    g_pred.regime = 1.0;
    g_pred.camouflage = 1.0;

    let mut g_proie = Genome::immobile(&c.creatures);
    g_proie.rayon = 1.0;

    let (mut m_recul, _) =
        Monde::nouveau_avec_population(c.clone(), vec![(g_pred.clone(), 1), (g_proie.clone(), 1)])
            .unwrap();
    let (mut m_bond, _) =
        Monde::nouveau_avec_population(c, vec![(g_pred, 1), (g_proie, 1)]).unwrap();

    for m in [&mut m_recul, &mut m_bond] {
        m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
        m.creatures[0].corps.orientation = 0.0;
        m.creatures[1].corps.position = Vec2::new(42.5, 40.0);
        m.reconstruire_grille_corps();
    }
    let budget_recul = m_recul.energie_totale_exacte();
    let budget_bond = m_bond.energie_totale_exacte();

    // Prédateur en marche arrière vs prédateur qui bondit vers l'avant.
    m_recul.creatures[0].commandes = vec![-0.8, -0.5];
    m_bond.creatures[0].commandes = vec![1.0, 1.0];

    let dt = m_recul.config.pas_de_temps;
    m_recul.morsures(dt);
    m_bond.morsures(dt);

    let perte_recul = m_recul.creatures[1].bilan.perdu_morsures.en_unites();
    let perte_bond = m_bond.creatures[1].bilan.perdu_morsures.en_unites();
    assert!(
        perte_bond > perte_recul * 5.0,
        "le bond vers l'avant ({perte_bond}) doit infliger bien plus qu'en recul ({perte_recul})"
    );
    assert_eq!(m_recul.energie_totale_exacte(), budget_recul);
    assert_eq!(m_bond.energie_totale_exacte(), budget_bond);
}

#[test]
fn niche_omnivore_reserve_les_essaims_et_favorise_fruits_et_carcasses() {
    let mut c = ConfigMonde {
        graine: 302,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 10_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..ConfigMonde::default()
    };
    c.predation.actif = true;
    c.predation.specialisation_digestive = true;
    c.predation.carcasse_viande_pure = true;
    c.flore.actif = true;
    c.flore.espece_fruit = 1;
    c.ecologie.actif = true;
    c.ecologie.niche_omnivore = true;
    c.ecologie.nombre_essaims = 1;
    c.ecologie.rayon_essaim = 10.0;
    c.ecologie.energie_essaim_par_s = 12.0;

    let g_herb = Genome::immobile(&c.creatures);
    let mut g_omni = Genome::immobile(&c.creatures);
    g_omni.machoire = Some(crate::genome::Machoire { taille: 0.6 });
    g_omni.regime = 0.5;
    let mut g_carn = Genome::immobile(&c.creatures);
    g_carn.machoire = Some(crate::genome::Machoire { taille: 0.6 });
    g_carn.regime = 1.0;

    let (mut m, _) =
        Monde::nouveau_avec_population(c, vec![(g_herb, 1), (g_omni, 1), (g_carn, 1)]).unwrap();
    let budget = m.energie_totale_exacte();

    // Place les 3 créatures exactement sur l'essaim.
    let pos_ess = m.essaims[0].position;
    for cr in &mut m.creatures {
        cr.corps.position = pos_ess;
        cr.energie = Energie::depuis_unites(40.0);
    }
    // Recalcule le budget après ajustement manuel d'énergie.
    let budget_ess = m.energie_totale_exacte();
    let dt = m.config.pas_de_temps;
    m.mettre_a_jour_ecologie(dt);
    assert_eq!(m.energie_totale_exacte(), budget_ess);
    assert_eq!(
        m.creatures[0].energie_mangee,
        Energie::ZERO,
        "herbivore pur ne récolte pas l'essaim"
    );
    assert!(
        m.creatures[1].energie_mangee > Energie::ZERO,
        "omnivore doit récolter l'essaim"
    );
    assert_eq!(
        m.creatures[2].energie_mangee,
        Energie::ZERO,
        "carnivore pur ne récolte pas l'essaim"
    );

    // Vérifie le bonus omnivore sur un fruit riche (vs 0,25 sans niche_omnivore).
    let bouche = m.creatures[1].vers_monde(
        m.creatures[1]
            .plan
            .organes_de_type(TypeOrgane::Bouche)
            .next()
            .unwrap()
            .position,
    );
    let avant_fruit = m.creatures[1].energie;
    let e_fruit = Energie::depuis_unites(10.0);
    m.reservoir -= e_fruit;
    m.granules.push(Granule {
        id: 99999,
        position: bouche,
        energie: e_fruit,
        origine: OrigineGranule::Repousse,
        espece: 1,
        age: 0,
        retiree: false,
    });
    let r_g = m.config.rayon_granule;
    m.grille_granules.inserer(99999, bouche, r_g);
    m.repas();
    let gain_fruit = (m.creatures[1].energie - avant_fruit).en_unites();
    assert!(
        gain_fruit > 7.5,
        "l'omnivore doit bien assimiler un fruit riche (attendu > 7,5 sur 10, obtenu {gain_fruit})"
    );
    assert_eq!(m.energie_totale_exacte(), budget_ess);
    let _ = budget;
}

#[test]
fn regles_meta_conservent_energie_et_derivent_clone() {
    let mut c = ConfigMonde {
        largeur: 100.0,
        hauteur: 100.0,
        energie_totale_max: 60_000.0,
        debit_nourriture: 20.0,
        granules_initiales: 200,
        ..Default::default()
    };
    c.evolution.actif = true;
    c.evolution.population_initiale = 20;
    c.evolution.population_min = 5;
    c.evolution.carnivores_min = 3;
    c.evolution.omnivores_min = 2;
    c.evolution.plancher_predateurs_jusqu_a = 3600.0;
    c.predation.actif = true;
    c.vol.actif = true;
    c.social.actif = true;
    c.cognition.actif = true;
    c.ecologie.actif = true;
    c.flore.actif = true;
    c.reproduction.actif = true;

    let mut monde = Monde::nouveau(c).unwrap();
    let budget = monde.energie_totale_exacte();
    for _ in 0..100 {
        monde.pas();
    }
    assert_eq!(monde.energie_totale_exacte(), budget);

    let mut copie = monde.clone();
    copie.desactiver_bequilles_predateurs();
    assert_eq!(copie.config().evolution.carnivores_min, 0);
    assert_eq!(copie.config().evolution.omnivores_min, 0);
    assert_eq!(copie.config().evolution.plancher_predateurs_jusqu_a, 0.0);

    let mut regles = copie.regles_meta();
    regles.cout_vol = 1.25;
    regles.cout_venin = 0.35;
    regles.amplitude_saison_debit = 0.25;
    copie.appliquer_regles_meta(regles).unwrap();
    copie.deriver_pour_clone(999, 7);

    // Une règle invalide doit être refusée sans modifier le monde.
    let mut invalide = regles;
    invalide.rendement_predation = -1.0;
    assert!(copie.appliquer_regles_meta(invalide).is_err());
    assert_eq!(copie.regles_meta().cout_vol, 1.25);

    for _ in 0..150 {
        monde.pas();
        copie.pas();
    }
    assert_eq!(monde.energie_totale_exacte(), budget);
    assert_eq!(copie.energie_totale_exacte(), budget);
    assert_ne!(monde.empreinte(), copie.empreinte());
}

#[test]
fn flore_vivante_niveaux_1_et_2_conserve_energie_et_reste_deterministe() {
    let faire = || {
        let mut c = ConfigMonde {
            graine: 55,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 60_000.0,
            debit_nourriture: 30.0,
            granules_initiales: 300,
            ..Default::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 30;
        c.evolution.population_min = 10;
        c.flore.actif = true;
        c.flore.part_fruits = 0.20;
        c.flore.part_toxiques = 0.15;
        c.flore.sol_vivant = true;
        c.flore.defense_adaptative = true;
        c.flore.flore_evolutive = true;
        c.flore.delai_endozoochorie = 2.0;
        c
    };

    let mut a = Monde::nouveau(faire()).unwrap();
    let mut b = Monde::nouveau(faire()).unwrap();
    let budget = a.energie_totale_exacte();
    assert!(a.sol_vivant().is_some());
    assert!(a.flore_dynamique().is_some());

    for _ in 0..600 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }
    assert_eq!(a.empreinte(), b.empreinte());
}

#[test]
fn plasticite_hebb_ctrnn_modifie_poids_en_vie_conserve_energie_et_determinisme() {
    let faire = || {
        let mut c = ConfigMonde {
            graine: 77,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 60_000.0,
            debit_nourriture: 35.0,
            granules_initiales: 400,
            ..Default::default()
        };
        c.evolution.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c.cognition.actif = true;
        c.cognition.plasticite_hebb_active = true;
        c.cognition.taux_hebb_max = 0.25;
        c
    };

    let mut g = Genome::braitenberg(&ConfigMonde::default().creatures);
    g.plasticite_hebb = 0.9;

    let (mut a, _) = Monde::nouveau_avec_population(faire(), vec![(g.clone(), 20)]).unwrap();
    let (mut b, _) = Monde::nouveau_avec_population(faire(), vec![(g, 20)]).unwrap();
    let budget = a.energie_totale_exacte();

    for _ in 0..400 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }
    assert_eq!(a.empreinte(), b.empreinte());
    let modes = a.metriques_modes();
    assert!(
        modes.derive_synaptique_moy > 0.0,
        "les cerveaux plastiques doivent apprendre en vie (dérive = {})",
        modes.derive_synaptique_moy
    );
}

#[test]
fn niche_construction_erosion_et_conservation_exacte_energie() {
    let faire = || {
        let mut c = ConfigMonde {
            graine: 12_001,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 20_000.0,
            granules_initiales: 40,
            ..Default::default()
        };
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.social.actif = true;
        c.niche.actif = true;
        c
    };
    let mut g = Genome::immobile(&ConfigMonde::default().creatures);
    g.biais_niche = 2.0; // sortie Niche ≈ 1.0 → construction de nid

    let (mut a, _) = Monde::nouveau_avec_population(faire(), vec![(g.clone(), 4)]).unwrap();
    let (mut b, _) = Monde::nouveau_avec_population(faire(), vec![(g, 4)]).unwrap();
    let budget = a.energie_totale_exacte();

    for _ in 0..120 {
        a.pas();
        b.pas();
        assert_eq!(a.energie_totale_exacte(), budget);
    }
    assert_eq!(a.empreinte(), b.empreinte());
    assert!(
        !a.nids().is_empty(),
        "des créatures avec biais_niche élevé doivent construire au moins un nid"
    );
    let energie_nids_avant: Energie = a.nids().iter().map(|n| n.energie_structure).sum();
    assert!(energie_nids_avant > Energie::ZERO);

    // On vérifie aussi l'abri thermique : en mode froid, la créature dans son nid a `abri_nid > 0`.
    assert!(
        a.creatures().iter().any(|c| c.abri_nid > 0.1),
        "les bâtisseurs doivent percevoir l'abri de leur nid"
    );
}

#[test]
fn niche_transport_saisie_et_depot_conservent_energie() {
    let mut c = ConfigMonde {
        graine: 12_002,
        largeur: 60.0,
        hauteur: 60.0,
        energie_totale_max: 10_000.0,
        debit_nourriture: 0.0,
        granules_initiales: 0,
        ..Default::default()
    };
    c.vie_interieure.actif = true;
    c.niche.actif = true;
    c.niche.delai_transport = 0.2;

    let mut g = Genome::immobile(&c.creatures);
    g.biais_niche = 0.5; // zone moyenne [0.35 ; 0.72) → saisir puis déposer

    let (mut m, _) = Monde::nouveau_avec_population(c, vec![(g, 1)]).unwrap();
    let budget = m.energie_totale_exacte();

    // Pose une granule exactement devant la bouche de la créature.
    let pos_bouche = {
        let cr = &m.creatures()[0];
        let bouche = cr.plan.organes_de_type(TypeOrgane::Bouche).next().unwrap();
        cr.vers_monde(bouche.position)
    };
    let e_g = m.energie_par_granule;
    m.reservoir -= e_g;
    m.creer_granule_complete(pos_bouche, OrigineGranule::Repousse, 0, e_g);
    assert_eq!(m.energie_totale_exacte(), budget);

    let mut a_porte = false;
    let mut a_depose = false;
    for _ in 0..40 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), budget);
        if m.creatures()[0].energie_transportee > Energie::ZERO {
            a_porte = true;
        } else if a_porte {
            a_depose = true;
            break;
        }
    }
    assert!(a_porte, "la créature doit saisir la granule en poche");
    assert!(
        a_depose,
        "la créature doit déposer la granule après le délai de transport"
    );
}

#[test]
fn niche_12b_protection_caches_et_nourrissage_juvenile_conservent_energie() {
    let mut c = ConfigMonde {
        graine: 12_003,
        largeur: 60.0,
        hauteur: 60.0,
        energie_totale_max: 20_000.0,
        debit_nourriture: 0.0,
        granules_initiales: 0,
        ..Default::default()
    };
    c.vie_interieure.actif = true;
    c.niche.actif = true;
    c.niche.protection_caches_nid = true;
    c.niche.soin_juveniles_nid = true;

    let mut g_parent = Genome::immobile(&c.creatures);
    g_parent.biais_niche = 0.5; // zone moyenne → dépôt
    let g_intrus = Genome::immobile(&c.creatures);

    let (mut m, _) =
        Monde::nouveau_avec_population(c, vec![(g_parent.clone(), 2), (g_intrus, 1)]).unwrap();
    let budget = m.energie_totale_exacte();

    // Place le parent (0) et le juvénile allié (1) dans un nid solide (lignée 1), et l'intrus (2) aussi.
    let pos_nid = Vec2::new(30.0, 30.0);
    let fondateur_allie = m.creatures[0].fondateur;
    m.creatures[1].fondateur = fondateur_allie;
    m.creatures[1].en_croissance = true;
    m.creatures[0].corps.position = pos_nid;
    m.creatures[1].corps.position = pos_nid + Vec2::new(1.0, 0.0);
    m.creatures[2].corps.position = pos_nid + Vec2::new(-1.0, 0.0);

    // Crée un nid solide appartenant au fondateur allié (prélève sur le réservoir pour conserver le budget).
    let e_nid = Energie::depuis_unites(30.0);
    m.reservoir -= e_nid;
    let id_nid = m.nouvel_identifiant();
    m.nids.push(Nid {
        id: id_nid,
        position: pos_nid,
        rayon: 7.5,
        energie_structure: e_nid,
        espece_id: 0,
        fondateur: fondateur_allie,
        age: 0,
        depots_caches: 0,
    });

    // 1. Pose une cache devant la bouche de l'intrus : il ne doit PAS pouvoir la manger.
    let bouche_intrus = {
        let cr = &m.creatures[2];
        let b = cr.plan.organes_de_type(TypeOrgane::Bouche).next().unwrap();
        cr.vers_monde(b.position)
    };
    let e_cache = Energie::depuis_unites(10.0);
    m.reservoir -= e_cache;
    m.creer_granule_complete(bouche_intrus, OrigineGranule::Repousse, 0, e_cache);

    // 2. Donne de la nourriture en poche au parent (0) et vérifie qu'elle nourrit le juvénile (1).
    let e_poche = Energie::depuis_unites(12.0);
    m.reservoir -= e_poche;
    m.creatures[0].energie_transportee = e_poche;
    let e_juv_avant = m.creatures[1].energie;
    let nb_gran_avant = m.granules.len();
    assert_eq!(m.energie_totale_exacte(), budget);

    m.pas();

    assert_eq!(m.energie_totale_exacte(), budget);
    assert_eq!(
        m.creatures[1].energie,
        m.creatures[1].bilan.reserve_attendue(),
        "le bilan d'énergie du juvénile nourri doit rester exact au millième"
    );
    assert!(
        m.creatures[1].energie > e_juv_avant + Energie::depuis_unites(10.0),
        "le juvénile allié au nid doit recevoir directement la nourriture déposée par le parent"
    );
    assert_eq!(
        m.granules.len(),
        nb_gran_avant,
        "l'intrus ne doit pas pouvoir piller une cache protégée dans un nid solide allié"
    );
}

#[test]
fn culture_signaux_multi_canaux_imitation_et_determinisme() {
    let mut c = ConfigMonde {
        graine: 13_001,
        largeur: 80.0,
        hauteur: 80.0,
        energie_totale_max: 20_000.0,
        debit_nourriture: 0.0,
        granules_initiales: 0,
        ..Default::default()
    };
    c.predation.actif = true;
    c.vie_interieure.actif = true;
    c.flore.actif = true;
    c.social.actif = true;
    c.niche.actif = true;
    c.culture.actif = true;

    let mut g_mentor = Genome::immobile(&c.creatures);
    g_mentor.biais_signal_a = 2.0; // émet SignalA fort
    g_mentor.biais_sorties = [1.5, -1.5];
    g_mentor.plasticite_delta = 1.0;

    let mut g_juv = Genome::immobile(&c.creatures);
    g_juv.plasticite_hebb = 0.8;
    g_juv.plasticite_delta = 1.0;
    // Câble EcouteA -> MotG pour tester l'imitation synaptique et la réception.
    g_juv.cables.push(crate::genome::CableGene {
        source: RefNeurone::Interne {
            etat: crate::genome::EtatInterne::EcouteA,
        },
        cible: RefNeurone::Sortie { cote: Cote::Gauche },
        poids: -0.5,
        actif: true,
    });

    let lancer = || {
        let (mut m, _) = Monde::nouveau_avec_population(
            c.clone(),
            vec![(g_mentor.clone(), 1), (g_juv.clone(), 1)],
        )
        .unwrap();
        let budget = m.energie_totale_exacte();

        // Place mentor (0) et juvénile (1) proches l'un de l'autre.
        m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
        m.creatures[1].corps.position = Vec2::new(45.0, 40.0);
        m.creatures[0].age = 500;
        m.creatures[1].age = 10;
        m.creatures[1].en_croissance = true;
        // Le mentor a plus d'énergie et connaît déjà la toxine (espèce 3) et le fruit (espèce 1).
        let bonus = Energie::depuis_unites(40.0);
        m.reservoir -= bonus;
        m.creatures[0].energie += bonus;
        m.creatures[0].bilan.gagne_plantes += bonus;
        m.creatures[0]
            .memoire_delta
            .apprendre_repas(1, 0.9, 1.0, 0.995);
        m.creatures[0]
            .memoire_delta
            .apprendre_repas(3, -0.9, 1.0, 0.995);

        for _ in 0..35 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
        }
        let val_fruit_juv = m.creatures[1].memoire_delta.valences()[1];
        let val_tox_juv = m.creatures[1].memoire_delta.valences()[3];
        (
            m.empreinte(),
            m.creatures[0].signal_a,
            m.creatures[1].ecoute_a,
            val_fruit_juv,
            val_tox_juv,
            m.stats_proto_langage().imitations_cumulees,
        )
    };

    let (emp1, sig_a, ec_a, v_fruit, v_tox, imits) = lancer();
    let (emp2, _, _, _, _, _) = lancer();
    assert_eq!(emp1, emp2, "la culture doit être strictement déterministe");
    assert!(sig_a > 0.7, "le mentor doit émettre SignalA (eu {sig_a})");
    assert!(
        ec_a > 0.5,
        "le juvénile proche doit percevoir EcouteA (eu {ec_a})"
    );
    assert!(
        v_fruit > 0.1 && v_tox < -0.1,
        "le juvénile doit hériter culturellement des valences DeltaNet du mentor (fruit={v_fruit}, tox={v_tox})"
    );
    assert!(
        imits >= 2,
        "au moins 2 imitations culturelles doivent être comptabilisées (eu {imits})"
    );
}

#[test]
#[ignore = "profileur de phases 17a : lancer en --release -- --ignored --nocapture"]
fn profiler_phases_etape17a() {
    use std::time::Instant;

    let mut cfg = ConfigMonde {
        largeur: 250.0,
        hauteur: 250.0,
        energie_totale_max: 500_000.0,
        granules_initiales: 2_500,
        debit_nourriture: 220.0,
        taille_cellule_grille: 8.0,
        ..ConfigMonde::default()
    };
    cfg.creatures.nombre = 0;
    cfg.predation.actif = true;
    cfg.vie_interieure.actif = true;
    cfg.vie_interieure.memoire_recurrente = true;
    cfg.social.actif = true;
    cfg.vol.actif = true;
    cfg.flore.actif = true;
    cfg.flore.sol_vivant = true;
    cfg.flore.flore_evolutive = true;
    cfg.cognition.actif = true;
    cfg.cognition.plasticite_hebb_active = true;
    cfg.ecologie.actif = true;
    cfg.niche.actif = true;
    cfg.culture.actif = true;
    cfg.culture.audition_stereo = true;
    cfg.culture.portee_signal = 65.0;
    cfg.evolution.actif = true;
    cfg.evolution.population_initiale = 0;
    cfg.evolution.population_min = 60;
    cfg.evolution.population_max = 1500;
    cfg.reproduction.actif = true;
    cfg.terrain.actif = true;
    cfg.terrain.vie_aquatique = true;

    // Crée 350 créatures avec cerveaux CTRNN riches (~40 câbles, 12 cachés) et signaux actifs.
    let mut g = Genome::braitenberg(&cfg.creatures);
    g.plasticite_hebb = 0.6;
    let mut gen_m = rng::creer(999);
    for _ in 0..80 {
        crate::mutation::muter(&mut g, &cfg.evolution, &cfg.predation, &mut gen_m);
    }
    let mut m = Monde::nouveau_avec_population(cfg, vec![(g, 350)])
        .unwrap()
        .0;

    let mut t_repousse = 0u128;
    let mut t_ecologie = 0u128;
    let mut t_percevoir = 0u128;
    let mut t_forces = 0u128;
    let mut t_integrer = 0u128;
    let mut t_grille = 0u128;
    let mut t_collisions = 0u128;
    let mut t_repas = 0u128;
    let mut t_niche = 0u128;
    let mut t_morsures = 0u128;
    let mut t_culture = 0u128;
    let mut t_fin = 0u128;

    let dt = m.config.pas_de_temps;
    for _ in 0..2000 {
        let t0 = Instant::now();
        m.repousse(dt);
        let t1 = Instant::now();
        m.mettre_a_jour_ecologie(dt);
        let t2 = Instant::now();
        m.percevoir_et_decider(false);
        let t3 = Instant::now();
        m.appliquer_forces();
        let t4 = Instant::now();
        m.integrer_et_contraindre(dt);
        let t5 = Instant::now();
        m.reconstruire_grille_corps();
        let t6 = Instant::now();
        m.collisions_entre_corps();
        let t7 = Instant::now();
        m.repas();
        let t8 = Instant::now();
        m.appliquer_niche(dt);
        let t9 = Instant::now();
        m.morsures(dt);
        let t10 = Instant::now();
        m.appliquer_culture(dt);
        let t11 = Instant::now();
        m.depenses(dt);
        m.morts();
        m.compacter();
        m.reproduction();
        m.plancher();
        m.nombre_de_pas += 1;
        let t12 = Instant::now();

        t_repousse += (t1 - t0).as_micros();
        t_ecologie += (t2 - t1).as_micros();
        t_percevoir += (t3 - t2).as_micros();
        t_forces += (t4 - t3).as_micros();
        t_integrer += (t5 - t4).as_micros();
        t_grille += (t6 - t5).as_micros();
        t_collisions += (t7 - t6).as_micros();
        t_repas += (t8 - t7).as_micros();
        t_niche += (t9 - t8).as_micros();
        t_morsures += (t10 - t9).as_micros();
        t_culture += (t11 - t10).as_micros();
        t_fin += (t12 - t11).as_micros();
    }
    let tot = (t_repousse
        + t_ecologie
        + t_percevoir
        + t_forces
        + t_integrer
        + t_grille
        + t_collisions
        + t_repas
        + t_niche
        + t_morsures
        + t_culture
        + t_fin)
        .max(1) as f64;
    println!(
        "=== PROFIL 2000 pas (pop fin={}, gran={}) : {:.1} ms ===",
        m.creatures.len(),
        m.granules.len(),
        tot / 1000.0
    );
    for (nom, us) in [
        ("percevoir_et_decider", t_percevoir),
        ("collisions_entre_corps", t_collisions),
        ("repas", t_repas),
        ("repousse", t_repousse),
        ("integrer_et_contraindre", t_integrer),
        ("fin (dep/mort/repro)", t_fin),
        ("ecologie", t_ecologie),
        ("niche", t_niche),
        ("morsures", t_morsures),
        ("reconstruire_grille_corps", t_grille),
        ("culture", t_culture),
        ("forces", t_forces),
    ] {
        println!(
            "  {nom:<26} {:7.2} ms ({:5.1} %)",
            us as f64 / 1000.0,
            us as f64 * 100.0 / tot
        );
    }

    // Sous-profilage chirurgical de percevoir_et_decider sur l'état final (100 itérations).
    let iters = 100usize;
    let t_a = Instant::now();
    for _ in 0..iters {
        m.grille_granules_vue.reconstruire(
            m.granules
                .iter()
                .filter(|g| !g.retiree)
                .map(|g| (g.position, g.espece)),
        );
    }
    let d_recons_g = t_a.elapsed().as_micros() as f64 / iters as f64;

    let t_b = Instant::now();
    let mut sink = 0.0f32;
    for _ in 0..iters {
        for c in &m.creatures {
            let (s, co) = c.corps.orientation.sin_cos();
            let r = percevoir_signaux_stereo_grille(
                &m.grille_emetteurs,
                c.id,
                c.corps.position,
                c.corps.orientation,
                s,
                co,
                c.espece_id,
                c.genome.classe(),
                &m.config.culture,
            );
            sink += r.0 + r.1 + r.2;
        }
    }
    let d_signaux = t_b.elapsed().as_micros() as f64 / iters as f64;

    let t_c = Instant::now();
    for _ in 0..iters {
        for c in &m.creatures {
            let r = percevoir_nids_allies(
                &m.nids,
                c.corps.position,
                c.corps.orientation,
                c.espece_id,
                c.fondateur,
                &m.config.niche,
            );
            sink += r.0 + r.1;
        }
    }
    let d_nids = t_c.elapsed().as_micros() as f64 / iters as f64;

    let t_d = Instant::now();
    let mut tamp = Vec::new();
    for _ in 0..iters {
        for c in &mut m.creatures {
            if let Pilote::Cerveau(ref cerv) = c.pilote {
                cerv.evaluer_ctrnn_module_avec(
                    &c.entrees,
                    &mut c.commandes,
                    &mut c.etats_caches,
                    &c.alphas_caches,
                    1.0,
                    &mut tamp,
                );
            }
        }
    }
    let d_ctrnn = t_d.elapsed().as_micros() as f64 / iters as f64;

    let t_e = Instant::now();
    for _ in 0..iters {
        m.percevoir_et_decider(false);
    }
    let d_total_p = t_e.elapsed().as_micros() as f64 / iters as f64;

    println!(
        "=== SOUS-PROFIL 1 pas (pop={}, gran={}, emet_vide={}) : {:.0} µs (sink={:.1}) ===",
        m.creatures.len(),
        m.granules.len(),
        m.grille_emetteurs.est_vide(),
        d_total_p,
        sink
    );
    println!(
        "  reconstruire_granules : {:7.1} µs ({:4.1} %)",
        d_recons_g,
        d_recons_g * 100.0 / d_total_p
    );
    println!(
        "  signaux_stereo        : {:7.1} µs ({:4.1} %)",
        d_signaux,
        d_signaux * 100.0 / d_total_p
    );
    println!(
        "  nids_allies           : {:7.1} µs ({:4.1} %)",
        d_nids,
        d_nids * 100.0 / d_total_p
    );
    println!(
        "  ctrnn_eval            : {:7.1} µs ({:4.1} %)",
        d_ctrnn,
        d_ctrnn * 100.0 / d_total_p
    );
    let reste_yeux = (d_total_p - d_recons_g - d_signaux - d_nids - d_ctrnn).max(0.0);
    println!(
        "  yeux (gran+corps+hebb): {:7.1} µs ({:4.1} %)",
        reste_yeux,
        reste_yeux * 100.0 / d_total_p
    );
}

#[test]
fn memoire_sociale_distingue_agresseur_et_allie_en_conservation_energie() {
    let mut cfg = ConfigMonde {
        largeur: 100.0,
        hauteur: 100.0,
        energie_totale_max: 20_000.0,
        granules_initiales: 40,
        debit_nourriture: 2.0,
        ..ConfigMonde::default()
    };
    cfg.creatures.nombre = 0;
    cfg.predation.actif = true;
    cfg.vie_interieure.actif = true;
    cfg.memoire_sociale.actif = true;
    cfg.memoire_sociale.portee_reconnaissance = 25.0;

    let mut g_obs = Genome::braitenberg(&cfg.creatures);
    g_obs.memoire_sociale = 1.0;
    // Câble ReputationProche → déplaceur gauche/droit : avance vers un allié (+),
    // recule/freine face à un tricheur (−).
    g_obs.biais_sorties = [0.5, 0.5];
    g_obs.cables.push(crate::genome::CableGene {
        source: RefNeurone::Interne {
            etat: crate::genome::EtatInterne::ReputationProche,
        },
        cible: RefNeurone::Sortie {
            cote: crate::genome::Cote::Gauche,
        },
        poids: 0.5,
        actif: true,
    });
    g_obs.cables.push(crate::genome::CableGene {
        source: RefNeurone::Interne {
            etat: crate::genome::EtatInterne::ReputationProche,
        },
        cible: RefNeurone::Sortie {
            cote: crate::genome::Cote::Droite,
        },
        poids: 0.5,
        actif: true,
    });

    let g_autre = Genome::immobile(&cfg.creatures);
    let simuler = |reputation: f32| {
        let mut m = Monde::nouveau_avec_population(
            cfg.clone(),
            vec![(g_obs.clone(), 1), (g_autre.clone(), 1)],
        )
        .unwrap()
        .0;
        let budget = m.energie_totale_exacte();
        // Place les deux créatures face à face à distance 8 u.
        m.creatures[0].corps.position = Vec2::new(40.0, 50.0);
        m.creatures[0].corps.orientation = 0.0;
        m.creatures[1].corps.position = Vec2::new(48.0, 50.0);
        m.creatures[1].corps.orientation = std::f32::consts::PI;
        let id_obs = m.creatures[0].id;
        let id_autre = m.creatures[1].id;
        assert!(m.enregistrer_interaction_sociale(id_obs, id_autre, reputation, 0.9));
        for _ in 0..30 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
        }
        (
            m.empreinte(),
            m.creatures[0].commandes[0],
            m.creatures[0].corps.position.x,
        )
    };

    let (emp_a1, cmd_allie, x_allie) = simuler(0.85);
    let (emp_a2, _, _) = simuler(0.85);
    let (_, cmd_tricheur, x_tricheur) = simuler(-0.85);

    assert_eq!(emp_a1, emp_a2, "mémoire sociale strictement déterministe");
    assert!(
        cmd_allie > cmd_tricheur + 0.35,
        "réponse motrice doit différencier allié ({cmd_allie}) et tricheur ({cmd_tricheur})"
    );
    assert!(
        x_allie > x_tricheur + 0.5,
        "l'observateur doit avancer davantage vers l'allié ({x_allie}) que vers le tricheur ({x_tricheur})"
    );
}

#[test]
fn kleptoparasitisme_poche_et_temoins_conservent_energie_exacte() {
    let mut cfg = ConfigMonde {
        graine: 17_002,
        largeur: 100.0,
        hauteur: 100.0,
        energie_totale_max: 30_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..Default::default()
    };
    cfg.creatures.nombre = 0;
    cfg.evolution.actif = false;
    cfg.vie_interieure.actif = true;
    cfg.niche.actif = true;
    cfg.memoire_sociale.actif = true;
    cfg.memoire_sociale.kleptoparasitisme_actif = true;
    cfg.memoire_sociale.part_vol_poche = 0.50;
    cfg.memoire_sociale.portee_reconnaissance = 25.0;
    cfg.memoire_sociale.penalite_trahison = 0.85;

    let mut g = Genome::immobile(&cfg.creatures);
    g.memoire_sociale = 1.0;

    let mut m = Monde::nouveau_avec_population(cfg, vec![(g, 3)]).unwrap().0;
    let budget = m.energie_totale_exacte();
    // Créature 0 : victime porteuse en poche ; Créature 1 : voleur affamé au contact ;
    // Créature 2 : témoin allié à 10 u.
    m.creatures[0].corps.position = Vec2::new(50.0, 50.0);
    m.creatures[1].corps.position = Vec2::new(52.2, 50.0);
    m.creatures[2].corps.position = Vec2::new(40.0, 50.0);
    // Déplace 10 u du réservoir dans la poche de la victime (conservation exacte).
    let don = Energie::depuis_unites(10.0);
    m.reservoir -= don;
    m.creatures[0].energie_transportee += don;
    // Rend le voleur plus affamé que la victime et de lignée distincte.
    let retrait = Energie::depuis_unites(25.0);
    m.creatures[1].energie -= retrait;
    m.reservoir += retrait;
    m.creatures[1].fondateur = m.creatures[1].id;
    m.creatures[2].fondateur = m.creatures[0].fondateur;
    m.grille_corps_a_jour = false;

    let id_voleur = m.creatures[1].id;
    let e_voleur_avant = m.creatures[1].energie;
    let poche_avant = m.creatures[0].energie_transportee;
    assert_eq!(m.energie_totale_exacte(), budget);

    // Avance jusqu'au pas 15 (période de `appliquer_memoire_sociale`).
    for _ in 0..16 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), budget);
    }

    assert!(
        m.creatures[0].energie_transportee < poche_avant,
        "la poche de la victime doit avoir été partiellement dérobée"
    );
    assert!(
        m.creatures[1].energie > e_voleur_avant,
        "le voleur doit avoir reçu l'énergie dérobée"
    );
    let (rep_vic, fam_vic) = m.creatures[0].memoire_sociale.consulter(id_voleur);
    let (rep_tem, fam_tem) = m.creatures[2].memoire_sociale.consulter(id_voleur);
    assert!(
        rep_vic < -0.5 && fam_vic > 0.3,
        "la victime doit mémoriser le voleur négativement (rep={rep_vic}, fam={fam_vic})"
    );
    assert!(
        rep_tem < -0.3 && fam_tem > 0.2,
        "le témoin allié doit aussi mémoriser le voleur négativement (rep={rep_tem}, fam={fam_tem})"
    );
}

#[test]
fn modulation_metabolique_allie_fiable_vs_tricheur_exacte() {
    let mut cfg = ConfigMonde {
        graine: 17_003,
        largeur: 100.0,
        hauteur: 100.0,
        energie_totale_max: 30_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..Default::default()
    };
    cfg.creatures.nombre = 0;
    cfg.evolution.actif = false;
    cfg.vie_interieure.actif = true;
    cfg.memoire_sociale.actif = true;
    cfg.memoire_sociale.portee_reconnaissance = 25.0;
    cfg.memoire_sociale.declin_par_s = 0.0;
    cfg.memoire_sociale.reduction_cout_allie_fiable = 0.25;
    cfg.memoire_sociale.surcout_stress_tricheur = 0.25;

    let mut g = Genome::immobile(&cfg.creatures);
    g.memoire_sociale = 1.0;

    let simuler = |rep: f32| {
        let mut m = Monde::nouveau_avec_population(cfg.clone(), vec![(g.clone(), 2)])
            .unwrap()
            .0;
        let budget = m.energie_totale_exacte();
        let id_obs = m.creatures[0].id;
        let id_autre = m.creatures[1].id;
        m.teleporter_creature(id_obs, Vec2::new(45.0, 50.0), 0.0);
        m.teleporter_creature(id_autre, Vec2::new(53.0, 50.0), std::f32::consts::PI);
        m.enregistrer_interaction_sociale(id_obs, id_autre, rep, 0.9);
        for _ in 0..60 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
        }
        m.creatures[0].energie
    };

    let e_allie = simuler(0.85);
    let e_neutre = simuler(0.0);
    let e_tricheur = simuler(-0.85);
    assert!(
        e_allie > e_neutre && e_neutre > e_tricheur,
        "coût métabolique doit favoriser l'allié fiable ({e_allie:?}) > neutre ({e_neutre:?}) > tricheur ({e_tricheur:?})"
    );
}

#[test]
fn outils_saisie_cassage_coque_et_conservation_exacte() {
    let mut cfg = ConfigMonde {
        graine: 17_301,
        largeur: 100.0,
        hauteur: 100.0,
        energie_totale_max: 30_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..Default::default()
    };
    cfg.creatures.nombre = 0;
    cfg.evolution.actif = false;
    cfg.vie_interieure.actif = true;
    cfg.outils.actif = true;
    cfg.outils.nombre_pierres = 0;
    cfg.outils.nombre_coques = 0;
    cfg.outils.debit_coques = 0.0;

    // Créature qui avance droit devant et maintient ActionOutil > 0,55.
    let mut g = Genome::braitenberg(&cfg.creatures);
    g.biais_sorties = [0.8, 0.8];
    g.biais_outil = 0.85;

    let mut m = Monde::nouveau_avec_population(cfg.clone(), vec![(g.clone(), 1)])
        .unwrap()
        .0;
    let budget = m.energie_totale_exacte();
    let id_c = m.creatures[0].id;
    m.teleporter_creature(id_c, Vec2::new(40.0, 50.0), 0.0);
    m.placer_objet_outil(Vec2::new(44.0, 50.0));
    assert!(
        m.placer_coque_dure(Vec2::new(51.0, 50.0), Energie::depuis_unites(45.0))
            .is_some()
    );
    assert_eq!(m.energie_totale_exacte(), budget);

    let mut a_porte = false;
    for _ in 0..180 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), budget);
        if m.creatures[0].objet_porte.is_some() {
            a_porte = true;
        }
    }
    assert!(a_porte, "la créature doit avoir saisi la pierre");
    assert_eq!(m.coques_cassees(), 1, "la coque dure doit avoir été cassée");
    assert!(
        m.creatures[0].energie_mangee.en_unites() >= 15.0,
        "la créature doit avoir consommé les granules libérées ({})",
        m.creatures[0].energie_mangee.en_unites()
    );

    // Contrôle sans pierre : exactement même arène, 0 coque cassée, 0 énergie mangée.
    let mut m_sans = Monde::nouveau_avec_population(cfg, vec![(g, 1)]).unwrap().0;
    let id_s = m_sans.creatures[0].id;
    m_sans.teleporter_creature(id_s, Vec2::new(40.0, 50.0), 0.0);
    m_sans.placer_coque_dure(Vec2::new(51.0, 50.0), Energie::depuis_unites(45.0));
    for _ in 0..180 {
        m_sans.pas();
        assert_eq!(m_sans.energie_totale_exacte(), budget);
    }
    assert_eq!(m_sans.coques_cassees(), 0);
    assert_eq!(m_sans.creatures[0].energie_mangee, Energie::ZERO);
}

#[test]
fn memoire_sociale_stereo_separe_spatialement_allie_et_tricheur_en_deux_cables() {
    let mut cfg = ConfigMonde {
        graine: 17_401,
        largeur: 100.0,
        hauteur: 100.0,
        energie_totale_max: 30_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..Default::default()
    };
    cfg.creatures.nombre = 0;
    cfg.evolution.actif = false;
    cfg.predation.actif = true;
    cfg.vie_interieure.actif = true;
    cfg.memoire_sociale.actif = true;
    cfg.memoire_sociale.perception_stereo = true;
    cfg.memoire_sociale.portee_reconnaissance = 25.0;
    cfg.memoire_sociale.declin_par_s = 0.0;

    // Deux seuls câbles croisés (schéma Braitenberg) :
    // ReputationGauche → MotD (+1,4) et ReputationDroite → MotG (+1,4).
    // Un allié à gauche accélère le moteur droit → tourne vers l'allié.
    // Un tricheur à gauche freine le moteur droit → s'écarte du tricheur !
    let mut g_obs = Genome::immobile(&cfg.creatures);
    g_obs.memoire_sociale = 1.0;
    g_obs.biais_sorties = [0.6, 0.6];
    g_obs.cables.push(crate::genome::CableGene {
        source: RefNeurone::Interne {
            etat: crate::genome::EtatInterne::ReputationGauche,
        },
        cible: RefNeurone::Sortie { cote: Cote::Droite },
        poids: 1.4,
        actif: true,
    });
    g_obs.cables.push(crate::genome::CableGene {
        source: RefNeurone::Interne {
            etat: crate::genome::EtatInterne::ReputationDroite,
        },
        cible: RefNeurone::Sortie { cote: Cote::Gauche },
        poids: 1.4,
        actif: true,
    });

    let g_autre = Genome::immobile(&cfg.creatures);
    let simuler = |rep: f32| {
        let mut m = Monde::nouveau_avec_population(
            cfg.clone(),
            vec![(g_obs.clone(), 1), (g_autre.clone(), 1)],
        )
        .unwrap()
        .0;
        let budget = m.energie_totale_exacte();
        let id_obs = m.creatures[0].id;
        let id_autre = m.creatures[1].id;
        // Partenaire placé 8 u devant-gauche (+30°).
        m.teleporter_creature(id_obs, Vec2::new(45.0, 50.0), 0.0);
        m.teleporter_creature(id_autre, Vec2::new(52.0, 54.0), std::f32::consts::PI);
        assert!(m.enregistrer_interaction_sociale(id_obs, id_autre, rep, 0.9));
        for _ in 0..90 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
        }
        (m.creatures[0].corps.position - m.creatures[1].corps.position).norme()
    };

    let dist_allie = simuler(0.85);
    let dist_tricheur = simuler(-0.85);
    assert!(
        dist_tricheur - dist_allie > 3.0,
        "2 câbles stéréo doivent suffire à approcher l'allié ({dist_allie:.2} u) et éviter le tricheur ({dist_tricheur:.2} u)"
    );
}

#[test]
fn outils_stereo_guide_vers_pierre_et_casse_coque_avec_conservation_energie() {
    let mut cfg = ConfigMonde {
        graine: 17_402,
        largeur: 100.0,
        hauteur: 100.0,
        energie_totale_max: 30_000.0,
        granules_initiales: 0,
        debit_nourriture: 0.0,
        ..Default::default()
    };
    cfg.creatures.nombre = 0;
    cfg.evolution.actif = false;
    cfg.vie_interieure.actif = true;
    cfg.outils.actif = true;
    cfg.outils.perception_stereo = true;
    cfg.outils.seuil_saisir = 0.35;
    cfg.outils.seuil_frapper = 0.25;
    cfg.outils.nombre_pierres = 0;
    cfg.outils.nombre_coques = 0;
    cfg.outils.debit_coques = 0.0;

    // Guidage stéréo pur (sans aucun script) :
    // OutilG/D → MotD/G (+1,8), CoqueG/D → MotD/G (+1,8), OutilG/D + PorteOutil → ActionOutil.
    let mut g = Genome::immobile(&cfg.creatures);
    g.biais_sorties = [0.25, 0.25];
    g.biais_outil = -0.2;
    for (src, dst, w) in [
        (
            RefNeurone::Interne {
                etat: crate::genome::EtatInterne::OutilGauche,
            },
            RefNeurone::Sortie { cote: Cote::Droite },
            1.8,
        ),
        (
            RefNeurone::Interne {
                etat: crate::genome::EtatInterne::OutilDroite,
            },
            RefNeurone::Sortie { cote: Cote::Gauche },
            1.8,
        ),
        (
            RefNeurone::Interne {
                etat: crate::genome::EtatInterne::CoqueGauche,
            },
            RefNeurone::Sortie { cote: Cote::Droite },
            1.8,
        ),
        (
            RefNeurone::Interne {
                etat: crate::genome::EtatInterne::CoqueDroite,
            },
            RefNeurone::Sortie { cote: Cote::Gauche },
            1.8,
        ),
        (
            RefNeurone::Interne {
                etat: crate::genome::EtatInterne::OutilGauche,
            },
            RefNeurone::ActionOutil,
            1.2,
        ),
        (
            RefNeurone::Interne {
                etat: crate::genome::EtatInterne::OutilDroite,
            },
            RefNeurone::ActionOutil,
            1.2,
        ),
        (
            RefNeurone::Interne {
                etat: crate::genome::EtatInterne::PorteOutil,
            },
            RefNeurone::ActionOutil,
            1.2,
        ),
    ] {
        g.cables.push(crate::genome::CableGene {
            source: src,
            cible: dst,
            poids: w,
            actif: true,
        });
    }

    let mut m = Monde::nouveau_avec_population(cfg, vec![(g, 1)]).unwrap().0;
    let budget = m.energie_totale_exacte();
    let id_c = m.creatures[0].id;
    m.teleporter_creature(id_c, Vec2::new(40.0, 50.0), 0.0);
    // Pierre légèrement à gauche, coque dure à droite plus loin.
    m.placer_objet_outil(Vec2::new(45.0, 52.0));
    assert!(
        m.placer_coque_dure(Vec2::new(52.0, 48.0), Energie::depuis_unites(55.0))
            .is_some()
    );
    assert_eq!(m.energie_totale_exacte(), budget);

    for _ in 0..300 {
        m.pas();
        assert_eq!(m.energie_totale_exacte(), budget);
    }
    assert_eq!(
        m.coques_cassees(),
        1,
        "le guidage stéréo doit mener à la pierre puis casser la coque décalée"
    );
}

#[test]
fn meta_plasticite_v21_conserve_energie_determinisme_et_derive_synaptique() {
    let faire_config = || {
        let mut c = ConfigMonde {
            graine: 1801,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 60_000.0,
            granules_initiales: 260,
            debit_nourriture: 12.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 18;
        c.evolution.population_min = 6;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c.cognition.actif = true;
        c.cognition.plasticite_hebb_active = false;
        c.cognition.meta_plasticite_active = true;
        c.cognition.proba_muter_plasticite_cable = 0.45;
        c.cognition.proba_basculer_modulateur = 0.20;
        c.reproduction.actif = true;
        c
    };

    // Créer une population de départ avec une synapse plastique + un caché modulateur
    // pour vérifier l'apprentissage en vie, le coût énergétique exact et le déterminisme.
    let cfg1 = faire_config();
    let mut g = Genome::braitenberg(&cfg1.creatures);
    g.neurones_caches.push(crate::genome::NeuroneCache {
        id: 10,
        biais: 0.2,
        tau: 2.0,
    });
    g.prochain_id = 11;
    g.cables.push(crate::genome::CableGene {
        source: crate::genome::RefNeurone::Entree {
            paire: 1,
            cote: crate::genome::Cote::Gauche,
            canal: 0,
        },
        cible: crate::genome::RefNeurone::Cache { id: 10 },
        poids: 1.0,
        actif: true,
    });
    g.regles_plasticite
        .push(crate::genome::ReglePlasticiteCable {
            source: g.cables[0].source,
            cible: g.cables[0].cible,
            plasticite: crate::cerveau::PlasticiteLocale {
                eta: 0.7,
                a: 1.0,
                b: 0.0,
                c: 0.0,
                d: 0.0,
                tau_eligibilite: 4.0,
            },
        });
    g.modulateurs_internes.push(10);
    g.valider().expect("génome V2.1 valide");

    let mut m1 = Monde::nouveau_avec_population(cfg1, vec![(g.clone(), 16)])
        .unwrap()
        .0;
    let mut m2 = Monde::nouveau_avec_population(faire_config(), vec![(g, 16)])
        .unwrap()
        .0;
    let budget = m1.energie_totale_exacte();
    assert_eq!(m1.empreinte(), m2.empreinte());

    for _ in 0..900 {
        m1.pas();
        m2.pas();
        assert_eq!(
            m1.energie_totale_exacte(),
            budget,
            "l'énergie doit rester exacte au millième avec la méta-plasticité V2.1"
        );
    }
    assert_eq!(
        m1.empreinte(),
        m2.empreinte(),
        "la méta-plasticité V2.1 doit être 100 % déterministe bit à bit"
    );
    let modes =
        crate::telemetrie::calculer_modes(m1.creatures(), crate::telemetrie::SEUIL_PERSISTANCE_GEN);
    assert!(
        modes.derive_synaptique_moy > 1e-4,
        "la dérive synaptique V2.1 doit être strictement positive (eu {})",
        modes.derive_synaptique_moy
    );
    assert!(
        modes.pct_synapses_plastiques > 0.0,
        "la télémétrie doit refléter les synapses plastiques actives"
    );
}

#[test]
fn memoire_rapide_v22_reussit_palier2_ood_sans_table_memoire_sociale() {
    // Test de vérité scientifique V2.2 (SUBSTRAT-V2.md §3 Pilier 1.3) :
    // `[memoire_sociale]` est TOTALEMENT DÉSACTIVÉ (zéro table sociale codée
    // en dur dans le moteur). La créature dispose uniquement de `MemoireRapide`
    // (*Fast Weights* clé→valeur neutre) et des signatures individuelles continues.
    // On teste deux paires de signatures OOD permutées + ablation causale.
    let faire_config = || {
        let mut c = ConfigMonde {
            graine: 1802,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 40_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = false;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c.memoire_sociale.actif = false;
        c.memoire_rapide.actif = true;
        c.memoire_rapide.portee_signature = 28.0;
        c.memoire_rapide.declin_par_s = 0.001;
        c.memoire_rapide.vitesse_ecriture = 6.0;
        c
    };

    let cfg0 = faire_config();
    let mut g = Genome::immobile(&cfg0.creatures);
    g.capacite_memoire_rapide = 1.0;
    g.biais_sorties = [0.35, 0.35];
    g.biais_memoire_porte = 1.5; // fermée à V=0 (1.5 − 0.9 − 0.9 < 0), ouverte dès |V| fort (> 0.8)
    // Deux neurones cachés asymétriques détectent |ValenceInterne| avec tanh :
    // H10 s'active sur valence positive, H11 sur valence négative.
    g.neurones_caches.push(crate::genome::NeuroneCache {
        id: 10,
        biais: -1.5,
        tau: 0.05,
    });
    g.neurones_caches.push(crate::genome::NeuroneCache {
        id: 11,
        biais: -1.5,
        tau: 0.05,
    });
    g.prochain_id = 12;
    g.biais_memoire_val0 = 0.5; // centré à 0 ; ValenceInterne pousse vers 1 (+) ou 0 (−)
    for (src, dst, w) in [
        (
            crate::genome::RefNeurone::Interne {
                etat: crate::genome::EtatInterne::ValenceInterne,
            },
            crate::genome::RefNeurone::Cache { id: 10 },
            3.0,
        ),
        (
            crate::genome::RefNeurone::Interne {
                etat: crate::genome::EtatInterne::ValenceInterne,
            },
            crate::genome::RefNeurone::Cache { id: 11 },
            -3.0,
        ),
        (
            crate::genome::RefNeurone::Cache { id: 10 },
            crate::genome::RefNeurone::MemoirePorte,
            1.0,
        ),
        (
            crate::genome::RefNeurone::Cache { id: 11 },
            crate::genome::RefNeurone::MemoirePorte,
            1.0,
        ),
        (
            crate::genome::RefNeurone::Interne {
                etat: crate::genome::EtatInterne::ValenceInterne,
            },
            crate::genome::RefNeurone::MemoireValEcrire0,
            0.6,
        ),
        // Guidage bilatéral croisé sur la valeur rappelée : +approche, −évite.
        (
            crate::genome::RefNeurone::Interne {
                etat: crate::genome::EtatInterne::MemoireGauche,
            },
            crate::genome::RefNeurone::Sortie {
                cote: crate::genome::Cote::Droite,
            },
            2.5,
        ),
        (
            crate::genome::RefNeurone::Interne {
                etat: crate::genome::EtatInterne::MemoireDroite,
            },
            crate::genome::RefNeurone::Sortie {
                cote: crate::genome::Cote::Gauche,
            },
            2.5,
        ),
        // Freiner / accélérer légèrement selon la valeur globale rappelée.
        (
            crate::genome::RefNeurone::Interne {
                etat: crate::genome::EtatInterne::MemoireGauche,
            },
            crate::genome::RefNeurone::Sortie {
                cote: crate::genome::Cote::Gauche,
            },
            -1.2,
        ),
        (
            crate::genome::RefNeurone::Interne {
                etat: crate::genome::EtatInterne::MemoireDroite,
            },
            crate::genome::RefNeurone::Sortie {
                cote: crate::genome::Cote::Droite,
            },
            -1.2,
        ),
    ] {
        g.cables.push(crate::genome::CableGene {
            source: src,
            cible: dst,
            poids: w,
            actif: true,
        });
    }
    g.valider().expect("génome V2.2 valide");

    let partenaire = Genome::immobile(&cfg0.creatures);

    // Exécute le protocole OOD pour une paire de signatures arbitraires `(sig_allie, sig_tricheur)`.
    let mesurer_ood = |sig_allie: [f32; 3], sig_tricheur: [f32; 3], ablation: bool| -> f32 {
        let (mut monde, _) = Monde::nouveau_avec_population(
            faire_config(),
            vec![(g.clone(), 1), (partenaire.clone(), 1)],
        )
        .unwrap();
        let id_obs = monde.creatures()[0].id;
        let id_p = monde.creatures()[1].id;
        let budget = monde.energie_totale_exacte();

        // 1. Rencontre d'apprentissage avec l'allié (valence positive +0.9).
        monde.definir_signature_creature(id_p, sig_allie);
        monde.teleporter_creature(id_obs, Vec2::new(46.0, 50.0), 0.0);
        monde.teleporter_creature(id_p, Vec2::new(54.0, 50.0), std::f32::consts::PI);
        monde.appliquer_valence_interne(id_obs, 0.9);
        for _ in 0..20 {
            monde.pas();
        }

        // 2. Rencontre d'apprentissage avec le tricheur (valence négative −0.9).
        monde.definir_signature_creature(id_p, sig_tricheur);
        monde.teleporter_creature(id_obs, Vec2::new(46.0, 50.0), 0.0);
        monde.teleporter_creature(id_p, Vec2::new(54.0, 50.0), std::f32::consts::PI);
        monde.creatures[0].neuromodulateur = -0.9;
        for _ in 0..20 {
            monde.pas();
        }
        // Retour à une valence neutre (0.0) avant l'évaluation comportementale.
        monde.creatures[0].neuromodulateur = 0.0;
        if ablation {
            assert!(monde.effacer_memoire_rapide_creature(id_obs));
        }
        assert_eq!(monde.energie_totale_exacte(), budget);

        // 3. Évaluation contrôlée (partenaire décalé à +25° à 8 u) sur deux clones de l'état.
        let mut m_allie = monde.clone();
        let mut m_tricheur = monde;
        let pos_part = Vec2::new(50.0 + 8.0 * 0.44f32.cos(), 50.0 + 8.0 * 0.44f32.sin());

        m_allie.definir_signature_creature(id_p, sig_allie);
        m_allie.teleporter_creature(id_obs, Vec2::new(50.0, 50.0), 0.0);
        m_allie.teleporter_creature(id_p, pos_part, std::f32::consts::PI);

        m_tricheur.definir_signature_creature(id_p, sig_tricheur);
        m_tricheur.teleporter_creature(id_obs, Vec2::new(50.0, 50.0), 0.0);
        m_tricheur.teleporter_creature(id_p, pos_part, std::f32::consts::PI);

        let (mut s_a, mut s_t) = (0.0f32, 0.0f32);
        for _ in 0..180 {
            m_allie.pas();
            m_tricheur.pas();
            s_a += (m_allie.creatures()[0].corps.position - m_allie.creatures()[1].corps.position)
                .norme();
            s_t += (m_tricheur.creatures()[0].corps.position
                - m_tricheur.creatures()[1].corps.position)
                .norme();
        }
        (s_t - s_a) / 180.0
    };

    // Manche OOD 1 : paire de signatures (X, Y)
    let delta1 = mesurer_ood([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], false);
    // Manche OOD 2 : signatures permutées et inédites (Z, −X)
    let delta2 = mesurer_ood([0.0, 0.0, 1.0], [-1.0, 0.2, 0.0], false);
    // Contrôle d'ablation causale : mémoire rapide effacée
    let delta_abl = mesurer_ood([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], true);

    assert!(
        delta1 > 1.5,
        "manche OOD 1 : la mémoire rapide doit différencier allié/tricheur (Δ={delta1:.2} u)"
    );
    assert!(
        delta2 > 1.5,
        "manche OOD 2 (permutée) : la généralisation OOD doit tenir (Δ={delta2:.2} u)"
    );
    assert!(
        delta_abl.abs() < 1e-4,
        "sous ablation de la mémoire rapide, l'écart doit être nul (eu {delta_abl:.4} u)"
    );
}

#[test]
fn memoire_rapide_v22_conserve_energie_et_determinisme_en_evolution() {
    let faire_config = || {
        let mut c = ConfigMonde {
            graine: 1803,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 60_000.0,
            granules_initiales: 260,
            debit_nourriture: 12.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 18;
        c.evolution.population_min = 6;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c.cognition.actif = true;
        c.cognition.meta_plasticite_active = true;
        c.reproduction.actif = true;
        c.memoire_rapide.actif = true;
        c
    };

    let mut m1 = Monde::nouveau(faire_config()).unwrap();
    let mut m2 = Monde::nouveau(faire_config()).unwrap();
    let budget = m1.energie_totale_exacte();
    assert_eq!(m1.empreinte(), m2.empreinte());
    for _ in 0..900 {
        m1.pas();
        m2.pas();
        assert_eq!(m1.energie_totale_exacte(), budget);
    }
    assert_eq!(
        m1.empreinte(),
        m2.empreinte(),
        "V2.1 + V2.2 doivent rester 100 % déterministes bit à bit"
    );
}

#[test]
fn objets_physiques_v23_verrou_cooperatif_solo_echoue_et_duo_fracture_energie_exacte() {
    let faire_config = || {
        let mut c = ConfigMonde {
            graine: 18_301,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 40_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.creatures.nombre = 0;
        c.evolution.actif = false;
        c.objets_physiques.actif = true;
        c.objets_physiques.nombre_legers = 0;
        c.objets_physiques.nombre_moyens = 0;
        c.objets_physiques.nombre_lourds = 0;
        c
    };

    let cfg0 = faire_config();
    // Génome témoin qui saisit un objet léger proche (`biais_prehension = 1.0`)
    // et applique une impulsion soutenue (`biais_impulsion = 1.0`).
    let mut g_acteur = Genome::immobile(&cfg0.creatures);
    g_acteur.biais_prehension = 1.0;
    g_acteur.biais_impulsion = 1.0;

    // 1. Créature isolée avec objet léger face à un objet lourd coopératif : échoue.
    let (mut m_solo, _) =
        Monde::nouveau_avec_population(faire_config(), vec![(g_acteur.clone(), 1)]).unwrap();
    let budget_solo = m_solo.energie_totale_exacte();
    let id_c0 = m_solo.creatures()[0].id;
    m_solo.teleporter_creature(id_c0, Vec2::new(37.2, 40.0), 0.0);
    m_solo
        .placer_objet_physique(ObjetPhysique::leger(0, Vec2::new(38.0, 40.0)))
        .unwrap();
    let id_lourd_s = m_solo
        .placer_objet_physique(ObjetPhysique::lourd_cooperatif(
            0,
            Vec2::new(40.0, 40.0),
            Energie::depuis_unites(160.0),
        ))
        .unwrap();
    for _ in 0..180 {
        m_solo.pas();
        assert_eq!(m_solo.energie_totale_exacte(), budget_solo);
    }
    assert_eq!(
        m_solo.objets_fractures(),
        0,
        "une créature seule même armée ne doit pas fracturer un objet lourd coopératif"
    );
    let obj_s = m_solo
        .objets_physiques()
        .iter()
        .find(|o| o.id == id_lourd_s)
        .expect("l'objet lourd doit rester intact en solo");
    assert!(
        (obj_s.position - Vec2::new(40.0, 40.0)).norme() < 1e-4,
        "une créature seule ne doit pas déplacer un objet lourd"
    );

    // 2. Duo coopératif (1 porteur d'objet léger + 1 pousseur) : déplace ET fracture !
    let mut g_pousseur = Genome::immobile(&cfg0.creatures);
    g_pousseur.biais_impulsion = 1.0;
    let (mut m_duo, _) =
        Monde::nouveau_avec_population(faire_config(), vec![(g_acteur, 1), (g_pousseur, 1)])
            .unwrap();
    let budget_duo = m_duo.energie_totale_exacte();
    let id_a = m_duo.creatures()[0].id;
    let id_b = m_duo.creatures()[1].id;
    m_duo.teleporter_creature(id_a, Vec2::new(37.2, 39.2), 0.0);
    m_duo.teleporter_creature(id_b, Vec2::new(37.2, 40.8), 0.0);
    m_duo
        .placer_objet_physique(ObjetPhysique::leger(0, Vec2::new(37.9, 39.2)))
        .unwrap();
    m_duo
        .placer_objet_physique(ObjetPhysique::lourd_cooperatif(
            0,
            Vec2::new(40.0, 40.0),
            Energie::depuis_unites(160.0),
        ))
        .unwrap();
    for _ in 0..180 {
        m_duo.pas();
        assert_eq!(m_duo.energie_totale_exacte(), budget_duo);
    }
    assert_eq!(
        m_duo.objets_fractures_coop(),
        1,
        "le duo coopératif doit fracturer l'objet lourd"
    );
    assert!(
        m_duo.granules().len() >= 4,
        "la fracture doit libérer les granules comestibles exactes"
    );
}

#[test]
fn objets_physiques_v23_liaison_abri_et_determinisme_evolution() {
    let faire_config = || {
        let mut c = ConfigMonde {
            graine: 18_302,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 60_000.0,
            granules_initiales: 220,
            debit_nourriture: 10.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 16;
        c.evolution.population_min = 6;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c.cognition.actif = true;
        c.cognition.meta_plasticite_active = true;
        c.memoire_rapide.actif = true;
        c.objets_physiques.actif = true;
        c.objets_physiques.nombre_legers = 8;
        c.objets_physiques.nombre_moyens = 6;
        c.objets_physiques.nombre_lourds = 4;
        c
    };

    let mut m1 = Monde::nouveau(faire_config()).unwrap();
    let mut m2 = Monde::nouveau(faire_config()).unwrap();
    let budget = m1.energie_totale_exacte();
    for _ in 0..600 {
        m1.pas();
        m2.pas();
        assert_eq!(m1.energie_totale_exacte(), budget);
    }
    assert_eq!(
        m1.empreinte(),
        m2.empreinte(),
        "V2.1 + V2.2 + V2.3 doivent rester 100 % déterministes bit à bit"
    );
}

#[test]
fn substrat_v2_complet_18d_conserve_energie_protege_modules_et_determinisme() {
    let faire_config = || {
        let mut c = ConfigMonde {
            graine: 18_401,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 65_000.0,
            granules_initiales: 240,
            debit_nourriture: 11.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 18;
        c.evolution.population_min = 6;
        c.evolution.proba_symetriser_circuit = 0.06;
        c.evolution.proba_dupliquer_module = 0.04;
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.vie_interieure.memoire_recurrente = true;
        c.cognition.actif = true;
        c.cognition.meta_plasticite_active = true;
        c.cognition.modularite_protegee = true;
        c.culture.actif = true;
        c.culture.audition_stereo = true;
        c.culture.spectre_vocal_actif = true;
        c.culture.observation_comportementale = true;
        c.memoire_rapide.actif = true;
        c.objets_physiques.actif = true;
        c.objets_physiques.nombre_legers = 8;
        c.objets_physiques.nombre_moyens = 6;
        c.objets_physiques.nombre_lourds = 4;
        c
    };

    let mut m1 = Monde::nouveau(faire_config()).unwrap();
    let mut m2 = Monde::nouveau(faire_config()).unwrap();
    let budget = m1.energie_totale_exacte();
    assert_eq!(m1.empreinte(), m2.empreinte());
    for _ in 0..600 {
        m1.pas();
        m2.pas();
        assert_eq!(m1.energie_totale_exacte(), budget);
    }
    assert_eq!(
        m1.empreinte(),
        m2.empreinte(),
        "le Substrat V2 complet (18a+18b+18c+18d) doit être 100 % déterministe bit à bit"
    );
}

#[test]
fn impulsion_v23_exige_cone_orientation_frontal_et_refuse_dos_tourne() {
    let faire_config = || {
        let mut c = ConfigMonde {
            graine: 19_601,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 40_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.creatures.nombre = 0;
        c.evolution.actif = false;
        c.objets_physiques.actif = true;
        c.objets_physiques.nombre_legers = 0;
        c.objets_physiques.nombre_moyens = 0;
        c.objets_physiques.nombre_lourds = 0;
        c
    };

    let cfg0 = faire_config();
    let mut g_frappeur = Genome::immobile(&cfg0.creatures);
    g_frappeur.biais_prehension = 1.0;
    g_frappeur.biais_impulsion = 1.0;

    // 1. Créature qui tourne le dos (π) ou le flanc (π/2, hors cône ±60°) :
    //    aucun impact, aucun déplacement, aucune fracture.
    for orientation in [std::f32::consts::PI, std::f32::consts::FRAC_PI_2] {
        let (mut m, _) =
            Monde::nouveau_avec_population(faire_config(), vec![(g_frappeur.clone(), 1)]).unwrap();
        let budget = m.energie_totale_exacte();
        let id_c = m.creatures()[0].id;
        m.teleporter_creature(id_c, Vec2::new(37.4, 40.0), orientation);
        m.placer_objet_physique(ObjetPhysique::leger(0, Vec2::new(37.4, 40.0)))
            .unwrap();
        let id_moy = m
            .placer_objet_physique(ObjetPhysique::moyen_energetique(
                0,
                Vec2::new(40.0, 40.0),
                Energie::depuis_unites(70.0),
            ))
            .unwrap();
        for _ in 0..120 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
        }
        assert_eq!(
            m.objets_fractures(),
            0,
            "orientation {orientation:.2} rad hors cône frontal ne doit pas fracturer"
        );
        let obj = m
            .objets_physiques()
            .iter()
            .find(|o| o.id == id_moy)
            .expect("l'objet moyen doit rester intact");
        assert!(
            (obj.integrite - 1.0).abs() < 1e-6,
            "intégrité doit rester à 1,0 hors cône frontal (eu {})",
            obj.integrite
        );
        assert!(
            (obj.position - Vec2::new(40.0, 40.0)).norme() < 1e-4,
            "l'objet ne doit pas être poussé dos tourné"
        );
    }

    // 2. Même configuration mais face à l'objet (orientation 0,35 rad ≈ 20° dans le cône ±60°) :
    //    percute et fracture en conservation exacte de l'énergie.
    let (mut m_face, _) =
        Monde::nouveau_avec_population(faire_config(), vec![(g_frappeur, 1)]).unwrap();
    let budget_f = m_face.energie_totale_exacte();
    let id_c = m_face.creatures()[0].id;
    m_face.teleporter_creature(id_c, Vec2::new(37.4, 40.0), 0.35);
    m_face
        .placer_objet_physique(ObjetPhysique::leger(0, Vec2::new(37.8, 40.0)))
        .unwrap();
    m_face
        .placer_objet_physique(ObjetPhysique::moyen_energetique(
            0,
            Vec2::new(40.0, 40.0),
            Energie::depuis_unites(70.0),
        ))
        .unwrap();
    for _ in 0..120 {
        m_face.pas();
        assert_eq!(m_face.energie_totale_exacte(), budget_f);
    }
    assert_eq!(
        m_face.objets_fractures(),
        1,
        "une créature orientée dans le cône frontal (±60°) avec outil doit fracturer l'objet moyen"
    );
}
