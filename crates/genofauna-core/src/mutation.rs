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
//! 8. insérer un neurone ;
//!
//! puis, seulement avec la prédation (Etape-5b §3.5) — sans elle, les
//! tirages sont exactement ceux de l'étape 5a :
//! 9. perturber la taille de la mâchoire (si elle existe) ;
//! 10. perturber le régime ;
//! 11. ajouter une mâchoire (s'il n'y en a pas) ;
//! 12. retirer la mâchoire (s'il y en a une).
//!
//! Les valeurs d'abord, la structure ensuite : un câble, un neurone ou une
//! mâchoire qui vient d'apparaître garde exactement ses valeurs de départ.
//! Avec la prédation, un nouveau câble peut partir de n'importe lequel des
//! trois canaux de chaque œil.
//!
//! Tous les tirages passent par le générateur donné : celui du petit,
//! `rng::deriver(graine, identifiant_du_petit)`. Le petit hérite donc d'un
//! génome déterministe. Chaque mutation garde le génome valide (bornes,
//! références, cerveau sans cycle).

use std::collections::{BTreeMap, BTreeSet};

use rand::RngExt;

use crate::cerveau::PlasticiteLocale;
use crate::config::{ConfigClimat, ConfigEvolution, ConfigPredation, ConfigVieInterieure};
use crate::culture::ConfigCulture;
use crate::flore::ConfigFlore;
use crate::genome::{
    ANGLE_OEIL_MAX, ANGLE_OEIL_MIN, CableGene, DEMI_ANGLE_MAX, DEMI_ANGLE_MIN, EtatInterne,
    FORCE_MAX, FORCE_MIN, Genome, MODULATEURS_INTERNES_MAX, Machoire, NeuroneCache, OptionsCerveau,
    PAIRES_YEUX_MAX, PORTEE_MAX, PORTEE_MIN, PaireYeux, RAYON_MAX, RAYON_MIN, REGIME_MAX,
    REGIME_MIN, RefNeurone, ReglePlasticiteCable, TAILLE_MACHOIRE_MAX, TAILLE_MACHOIRE_MIN,
};
use crate::memoire_rapide::ConfigMemoireRapide;
use crate::memoire_sociale::ConfigMemoireSociale;
use crate::niche::ConfigNiche;
use crate::objets_physiques::ConfigObjetsPhysiques;
use crate::outils::ConfigOutils;
use crate::rng::{Generateur, gaussienne, tirer, uniforme};
use crate::social::ConfigSocial;

/// Nombre d'essais pour trouver deux neurones à relier (mutation « ajouter
/// un câble ») : au-delà, la mutation est abandonnée.
pub const ESSAIS_AJOUT_CABLE: u32 = 20;

/// Plafond de neurones cachés pour les mutations modulaires et symétriques
/// (étape 14a), empêchant tout gonflement explosif en l'absence de sélection.
pub const MAX_NEURONES_CACHES_MODULAIRE: usize = 64;

/// Applique les mutations au génome, dans l'ordre fixe décrit en tête du
/// module (sans vie intérieure).
pub fn muter(genome: &mut Genome, e: &ConfigEvolution, p: &ConfigPredation, g: &mut Generateur) {
    muter_avec_internes(genome, e, p, &ConfigVieInterieure::default(), g);
}

/// Comme [`muter`], en autorisant aussi le câblage depuis les états internes
/// (`faim`, `peur`, `fatigue`) lorsque `v.actif` est vrai (étape 7a).
pub fn muter_avec_internes(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    g: &mut Generateur,
) {
    muter_noyau(
        genome,
        e,
        p,
        v,
        &ConfigSocial::default(),
        &ConfigNiche::default(),
        &ConfigCulture::default(),
        false,
        false,
        false,
        false,
        false,
        false,
        g,
    );
}

#[allow(clippy::too_many_arguments)]
fn muter_noyau(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    social: &ConfigSocial,
    niche: &ConfigNiche,
    culture: &ConfigCulture,
    avec_memoire_sociale: bool,
    avec_memoire_sociale_stereo: bool,
    avec_outils: bool,
    avec_outils_stereo: bool,
    avec_memoire_rapide: bool,
    avec_objets_physiques: bool,
    g: &mut Generateur,
) {
    perturber_corps(genome, e, g);
    perturber_poids(genome, e, g);
    perturber_biais(genome, e, g);
    if social.actif && tirer(g, e.proba_perturber_biais) {
        genome.biais_cri += gaussienne(g, e.ecart_type_biais);
    }
    if niche.actif && tirer(g, e.proba_perturber_biais) {
        genome.biais_niche += gaussienne(g, e.ecart_type_biais);
    }
    if culture.actif {
        if tirer(g, e.proba_perturber_biais) {
            genome.biais_signal_a += gaussienne(g, e.ecart_type_biais);
        }
        if tirer(g, e.proba_perturber_biais) {
            genome.biais_signal_b += gaussienne(g, e.ecart_type_biais);
        }
        if culture.spectre_vocal_actif {
            for bv in &mut genome.biais_vocal {
                if tirer(g, e.proba_perturber_biais) {
                    *bv += gaussienne(g, e.ecart_type_biais);
                }
            }
        }
    }
    if avec_outils && tirer(g, e.proba_perturber_biais) {
        genome.biais_outil += gaussienne(g, e.ecart_type_biais);
    }
    if avec_memoire_rapide {
        if tirer(g, e.proba_perturber_biais) {
            genome.biais_memoire_porte += gaussienne(g, e.ecart_type_biais);
        }
        if tirer(g, e.proba_perturber_biais) {
            genome.biais_memoire_val0 += gaussienne(g, e.ecart_type_biais);
        }
        if tirer(g, e.proba_perturber_biais) {
            genome.biais_memoire_val1 += gaussienne(g, e.ecart_type_biais);
        }
    }
    if avec_objets_physiques {
        if tirer(g, e.proba_perturber_biais) {
            genome.biais_prehension += gaussienne(g, e.ecart_type_biais);
        }
        if tirer(g, e.proba_perturber_biais) {
            genome.biais_impulsion += gaussienne(g, e.ecart_type_biais);
        }
        if tirer(g, e.proba_perturber_biais) {
            genome.biais_liaison += gaussienne(g, e.ecart_type_biais);
        }
    }
    if v.memoire_recurrente {
        perturber_taus(genome, v, g);
    }
    if genome.paires_yeux.len() < PAIRES_YEUX_MAX && tirer(g, e.proba_ajouter_yeux) {
        ajouter_paire_yeux(genome, g);
    }
    if genome.paires_yeux.len() > 1 && tirer(g, e.proba_retirer_yeux) {
        let rang = choisir(g, genome.paires_yeux.len());
        let id = genome.paires_yeux[rang].id;
        retirer_paire_yeux(genome, id);
    }
    let nombre_canaux = p.nombre_canaux() + usize::from(social.actif && p.actif);
    let opt_cerveau = OptionsCerveau {
        nombre_canaux,
        nb_internes_vie: v.nombre_entrees(),
        avec_cri: social.actif,
        avec_niche: niche.actif,
        avec_culture: culture.actif,
        avec_stereo: culture.audition_stereo,
        avec_spectre_vocal: culture.spectre_vocal_actif,
        avec_observation: culture.observation_comportementale,
        avec_memoire_sociale,
        avec_memoire_sociale_stereo,
        avec_outils,
        avec_outils_stereo,
        avec_memoire_rapide,
        avec_objets_physiques,
        recurrent: v.memoire_recurrente,
    };
    if tirer(g, e.proba_ajouter_cable) {
        if v.memoire_recurrente {
            ajouter_cable_ctrnn_options(
                genome,
                e.poids_nouveau_cable_max,
                v.poids_initial_recurrent_max,
                v.proba_cable_recurrent,
                opt_cerveau,
                g,
            );
        } else {
            ajouter_cable_complet_options(genome, e.poids_nouveau_cable_max, opt_cerveau, g);
        }
    }
    if tirer(g, e.proba_desactiver_cable) {
        desactiver_cable(genome, g);
    }
    if tirer(g, e.proba_inserer_neurone) {
        // En mode CTRNN, un nouveau neurone caché démarre rapide (`tau_min`)
        // afin de préserver le réflexe du câble coupé (mutation douce) ;
        // `perturber_taus` allonge ensuite `τ` si la mémoire aide la survie.
        let tau_init = if v.memoire_recurrente {
            Some(v.tau_min)
        } else {
            None
        };
        inserer_neurone_avec_tau(genome, tau_init, g);
    }
    if e.elaguer_neurones_orphelins {
        elaguer_neurones_orphelins(genome);
    }
    if e.proba_symetriser_circuit > 0.0 && tirer(g, e.proba_symetriser_circuit) {
        symetriser_circuit(genome, v.memoire_recurrente, g);
    }
    if e.proba_dupliquer_module > 0.0 && tirer(g, e.proba_dupliquer_module) {
        dupliquer_module(genome, v.memoire_recurrente, g);
    }
    if p.actif {
        muter_predation(genome, p, g);
    }
    if social.actif && tirer(g, social.proba_perturber_carapace) {
        let bruit = gaussienne(g, social.ecart_type_carapace);
        genome.carapace = (genome.carapace + bruit).clamp(0.0, 1.0);
    }
}

/// Comme [`muter_avec_internes`], en mutant aussi le gène `vision_nocturne`
/// lorsque le cycle jour/nuit est actif (`climat.duree_jour > 0`, étape 8b.1).
/// Sans cycle jour/nuit, aucun tirage supplémentaire n'est consommé.
pub fn muter_complet(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    climat: &ConfigClimat,
    g: &mut Generateur,
) {
    muter_avec_internes(genome, e, p, v, g);
    if climat.duree_jour > 0.0 && tirer(g, climat.proba_perturber_vision_nocturne) {
        let bruit = gaussienne(g, climat.ecart_type_vision_nocturne);
        genome.vision_nocturne = (genome.vision_nocturne + bruit).clamp(0.0, 1.0);
    }
}

/// Mutation complète incluant `[climat]`, `[flore]` (8b.3a) et `[social]`
/// (8b.3b : carapace, biais de cri, câbles sur canal `Allie` et sortie `Cri`).
/// Lorsque `social.actif` est faux, le flux aléatoire est strictement identique
/// à `muter_complet` + `muter_flore`.
#[allow(clippy::too_many_arguments)]
pub fn muter_tout(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    climat: &ConfigClimat,
    flore: &ConfigFlore,
    social: &ConfigSocial,
    g: &mut Generateur,
) {
    muter_tout_niche(
        genome,
        e,
        p,
        v,
        climat,
        flore,
        social,
        &ConfigNiche::default(),
        g,
    );
}

/// Mutation complète incluant `[niche]` (étape 12 : biais `Niche` et câbles
/// sur les entrées `Transport`/`AbriNid`/`CapNid` et la sortie `Niche`).
#[allow(clippy::too_many_arguments)]
pub fn muter_tout_niche(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    climat: &ConfigClimat,
    flore: &ConfigFlore,
    social: &ConfigSocial,
    niche: &ConfigNiche,
    g: &mut Generateur,
) {
    muter_tout_culture(
        genome,
        e,
        p,
        v,
        climat,
        flore,
        social,
        niche,
        &ConfigCulture::default(),
        g,
    );
}

/// Mutation complète incluant `[culture]` (étape 13 : biais `SignalA`/`SignalB`
/// et câbles sur `EcouteA`/`EcouteB`/`CapSignal` → `SignalA`/`SignalB`).
#[allow(clippy::too_many_arguments)]
pub fn muter_tout_culture(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    climat: &ConfigClimat,
    flore: &ConfigFlore,
    social: &ConfigSocial,
    niche: &ConfigNiche,
    culture: &ConfigCulture,
    g: &mut Generateur,
) {
    muter_tout_social_mem(
        genome,
        e,
        p,
        v,
        climat,
        flore,
        social,
        niche,
        culture,
        &ConfigMemoireSociale::default(),
        g,
    );
}

/// Mutation complète incluant `[memoire_sociale]` (étape 17b — Palier 2).
/// Sans mémoire sociale active, aucun tirage aléatoire supplémentaire n'est consommé.
#[allow(clippy::too_many_arguments)]
pub fn muter_tout_social_mem(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    climat: &ConfigClimat,
    flore: &ConfigFlore,
    social: &ConfigSocial,
    niche: &ConfigNiche,
    culture: &ConfigCulture,
    memoire_sociale: &ConfigMemoireSociale,
    g: &mut Generateur,
) {
    muter_tout_outils(
        genome,
        e,
        p,
        v,
        climat,
        flore,
        social,
        niche,
        culture,
        memoire_sociale,
        &ConfigOutils::default(),
        g,
    );
}

/// Mutation complète incluant `[outils]` (étape 17c — Palier 3).
/// Sans `[outils]` actif, aucun tirage aléatoire supplémentaire n'est consommé.
#[allow(clippy::too_many_arguments)]
pub fn muter_tout_outils(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    climat: &ConfigClimat,
    flore: &ConfigFlore,
    social: &ConfigSocial,
    niche: &ConfigNiche,
    culture: &ConfigCulture,
    memoire_sociale: &ConfigMemoireSociale,
    outils: &ConfigOutils,
    g: &mut Generateur,
) {
    muter_tout_memoire_rapide(
        genome,
        e,
        p,
        v,
        climat,
        flore,
        social,
        niche,
        culture,
        memoire_sociale,
        outils,
        &ConfigMemoireRapide::default(),
        g,
    );
}

/// Mutation complète incluant `[memoire_rapide]` (V2.2 — étape 18b).
/// Sans `[memoire_rapide]` actif, aucun tirage aléatoire supplémentaire n'est consommé.
#[allow(clippy::too_many_arguments)]
pub fn muter_tout_memoire_rapide(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    climat: &ConfigClimat,
    flore: &ConfigFlore,
    social: &ConfigSocial,
    niche: &ConfigNiche,
    culture: &ConfigCulture,
    memoire_sociale: &ConfigMemoireSociale,
    outils: &ConfigOutils,
    memoire_rapide: &ConfigMemoireRapide,
    g: &mut Generateur,
) {
    muter_tout_v2(
        genome,
        e,
        p,
        v,
        climat,
        flore,
        social,
        niche,
        culture,
        memoire_sociale,
        outils,
        memoire_rapide,
        &ConfigObjetsPhysiques::default(),
        g,
    );
}

/// Mutation complète V2 incluant `[objets_physiques]` (V2.3 — étape 18c).
/// Aucun tirage aléatoire supplémentaire n'est consommé lorsque le module est inactif.
#[allow(clippy::too_many_arguments)]
pub fn muter_tout_v2(
    genome: &mut Genome,
    e: &ConfigEvolution,
    p: &ConfigPredation,
    v: &ConfigVieInterieure,
    climat: &ConfigClimat,
    flore: &ConfigFlore,
    social: &ConfigSocial,
    niche: &ConfigNiche,
    culture: &ConfigCulture,
    memoire_sociale: &ConfigMemoireSociale,
    outils: &ConfigOutils,
    memoire_rapide: &ConfigMemoireRapide,
    objets_physiques: &ConfigObjetsPhysiques,
    g: &mut Generateur,
) {
    muter_noyau(
        genome,
        e,
        p,
        v,
        social,
        niche,
        culture,
        memoire_sociale.actif,
        memoire_sociale.perception_stereo,
        outils.actif,
        outils.perception_stereo,
        memoire_rapide.actif,
        objets_physiques.actif,
        g,
    );
    if climat.duree_jour > 0.0 && tirer(g, climat.proba_perturber_vision_nocturne) {
        let bruit = gaussienne(g, climat.ecart_type_vision_nocturne);
        genome.vision_nocturne = (genome.vision_nocturne + bruit).clamp(0.0, 1.0);
    }
    muter_flore(genome, flore, g);
    if memoire_sociale.actif && tirer(g, memoire_sociale.proba_perturber_memoire) {
        let bruit = gaussienne(g, memoire_sociale.ecart_type_memoire);
        genome.memoire_sociale = (genome.memoire_sociale + bruit).clamp(0.0, 1.0);
    }
    if memoire_rapide.actif && tirer(g, memoire_rapide.proba_perturber_capacite) {
        let bruit = gaussienne(g, memoire_rapide.ecart_type_capacite);
        genome.capacite_memoire_rapide = (genome.capacite_memoire_rapide + bruit).clamp(0.0, 1.0);
    }
    if memoire_rapide.actif && memoire_rapide.encodage_valeur_centre {
        genome.biais_memoire_val0 = genome.biais_memoire_val0.clamp(-0.9, 0.9);
        genome.biais_memoire_val1 = genome.biais_memoire_val1.clamp(-0.9, 0.9);
    }
}

/// Mute le gène de plasticité associative DeltaNet lorsque `[flore]` est actif
/// (étape 8b.3a). Sans flore diversifiée, aucun tirage aléatoire n'est consommé.
pub fn muter_flore(genome: &mut Genome, flore: &crate::flore::ConfigFlore, g: &mut Generateur) {
    if flore.actif && tirer(g, flore.proba_perturber_delta) {
        let bruit = gaussienne(g, flore.ecart_type_delta);
        genome.plasticite_delta = (genome.plasticite_delta + bruit).clamp(0.0, 1.0);
    }
}

/// Mute le gène `aquatique` lorsque `terrain.actif && terrain.vie_aquatique`
/// (étape 8b.3c). Inactif par défaut : aucun tirage consommé sinon.
pub fn muter_aquatique(
    genome: &mut Genome,
    terrain: &crate::terrain::ConfigTerrain,
    g: &mut Generateur,
) {
    if terrain.actif && terrain.vie_aquatique && tirer(g, terrain.proba_perturber_aquatique) {
        let bruit = gaussienne(g, terrain.ecart_type_aquatique);
        genome.aquatique = (genome.aquatique + bruit).clamp(0.0, 1.0);
    }
}

/// Mute le gène `vol` lorsque `vol.actif` (étape 9a). Inactif par défaut :
/// aucun tirage aléatoire consommé sinon.
pub fn muter_vol(genome: &mut Genome, vol: &crate::vol::ConfigVol, g: &mut Generateur) {
    if vol.actif && tirer(g, vol.proba_perturber_vol) {
        let bruit = gaussienne(g, vol.ecart_type_vol);
        genome.vol = (genome.vol + bruit).clamp(0.0, 1.0);
    }
}

/// Mute le gène `camouflage` (étape 10b), `plasticite_hebb` (étape 11) et
/// la méta-plasticité locale V2.1 (étape 18a : règles ABCD par câble, traces
/// d'éligibilité, borne de poids anti-saturation et neurones modulateurs
/// internes) lorsque les options correspondantes sont actives. Aucun tirage
/// consommé sinon.
pub fn muter_cognition(
    genome: &mut Genome,
    cognition: &crate::cognition::ConfigCognition,
    g: &mut Generateur,
) {
    if cognition.actif && tirer(g, cognition.proba_perturber_camouflage) {
        let bruit = gaussienne(g, cognition.ecart_type_camouflage);
        genome.camouflage = (genome.camouflage + bruit).clamp(0.0, 1.0);
    }
    if cognition.actif
        && cognition.plasticite_hebb_active
        && tirer(g, cognition.proba_perturber_hebb)
    {
        let bruit = gaussienne(g, cognition.ecart_type_hebb);
        genome.plasticite_hebb = (genome.plasticite_hebb + bruit).clamp(0.0, 1.0);
    }
    if cognition.actif && cognition.meta_plasticite_active {
        muter_meta_plasticite(genome, cognition, g);
    }
    if cognition.actif && cognition.modularite_protegee {
        muter_modularite_protegee(genome, cognition, g);
    }
}

/// Nombre maximal de modules cérébraux protégés distincts (V2.4 — 18d).
const MAX_MODULES_PROTEGES: usize = 16;

/// Gère la modularité cérébrale protégée anti-bloat (V2.4 — étape 18d) :
/// - attribue des identifiants de modules (`1..=16`) aux neurones cachés,
/// - fait évoluer le taux de mutation propre de chaque module dans `[0,05 ; 2,0]`,
/// - élague doucement les câbles quasi-nuls (`|w| < 0,025`) au-delà de
///   `cognition.seuil_elagage_bloat` afin d'éviter la dilution des circuits.
fn muter_modularite_protegee(
    genome: &mut Genome,
    cognition: &crate::cognition::ConfigCognition,
    g: &mut Generateur,
) {
    // 1. Purge des entrées orphelines sur des neurones cachés disparus.
    let ids_caches: BTreeSet<u32> = genome.neurones_caches.iter().map(|n| n.id).collect();
    genome
        .modules_caches
        .retain(|(id, _)| ids_caches.contains(id));

    // 2. Attribution déterministe d'un module aux neurones cachés non encore classés
    //    (groupes de ~4 neurones par module, jusqu'à MAX_MODULES_PROTEGES).
    for nc in &genome.neurones_caches {
        if genome.module_du_cache(nc.id) == 0 {
            let rang = genome.modules_caches.len();
            let mod_id = ((rang / 4) % MAX_MODULES_PROTEGES) as u16 + 1;
            genome.modules_caches.push((nc.id, mod_id));
            while genome.taux_mutation_modules.len() < mod_id as usize {
                genome.taux_mutation_modules.push(1.0);
            }
        }
    }
    genome.modules_caches.sort_unstable_by_key(|&(id, _)| id);

    // 3. Évolution du taux de mutation propre par module (log-normal doux).
    for taux in &mut genome.taux_mutation_modules {
        if tirer(g, cognition.proba_muter_taux_module) {
            let f = gaussienne(g, 0.25).exp();
            *taux = (*taux * f).clamp(0.05, 2.0);
        }
    }

    // 4. Élagage doux anti-bloat : au-delà du seuil de câbles actifs, désactive
    //    le câble actif le plus proche de zéro (`|w| < 0,025`), puis purge proprement
    //    les câbles inactifs et règles de plasticité orphelines.
    if cognition.seuil_elagage_bloat > 0
        && genome.nombre_cables_actifs() > cognition.seuil_elagage_bloat
    {
        let mut faible: Option<(usize, f32)> = None;
        for (idx, c) in genome.cables.iter().enumerate() {
            if !c.actif {
                continue;
            }
            let aw = c.poids.abs();
            if aw < 0.025 && faible.is_none_or(|(_, best)| aw < best) {
                faible = Some((idx, aw));
            }
        }
        if let Some((idx, _)) = faible {
            genome.cables[idx].actif = false;
            elaguer_neurones_orphelins(genome);
        }
    }
}

/// Mute les règles de plasticité locale hétérogène (V2.1 — Étape 18a) et les
/// neurones cachés neuromodulateurs internes. Maintient `regles_plasticite`
/// et `modulateurs_internes` triés, dédupliqués et cohérents avec le graphe.
fn muter_meta_plasticite(
    genome: &mut Genome,
    cognition: &crate::cognition::ConfigCognition,
    g: &mut Generateur,
) {
    // 1. Borne anti-saturation des poids synaptiques (évite qu'un câble ancien
    //    dérivé à ±24 n'écrase toute nouvelle plasticité ou circuit émergent).
    let w_max = cognition.poids_meta_max;
    for c in &mut genome.cables {
        c.poids = c.poids.clamp(-w_max, w_max);
    }

    // 2. Indexe les règles existantes par (source, cible) dans une BTreeMap
    //    déterministe pour une mise à jour en O(log K).
    let mut table: BTreeMap<(RefNeurone, RefNeurone), PlasticiteLocale> = genome
        .regles_plasticite
        .iter()
        .map(|r| ((r.source, r.cible), r.plasticite))
        .collect();

    let mut cables_actifs_presents: BTreeSet<(RefNeurone, RefNeurone)> = BTreeSet::new();
    for c in &genome.cables {
        if !c.actif {
            continue;
        }
        cables_actifs_presents.insert((c.source, c.cible));
        if !tirer(g, cognition.proba_muter_plasticite_cable) {
            continue;
        }
        let cle = (c.source, c.cible);
        let entree = table.entry(cle).or_default();
        if !entree.est_active() {
            // Réveil d'une synapse jusque-là innée/figée : on lui donne un taux
            // modéré et une règle ABCD initiale diversifiée (majoritairement hebbienne).
            let u_eta: f32 = g.random();
            let u_a: f32 = g.random();
            let u_b: f32 = g.random();
            let u_c: f32 = g.random();
            let u_d: f32 = g.random();
            let u_tau: f32 = g.random();
            entree.eta = 0.10 + 0.45 * u_eta;
            entree.a = -0.3 + 1.3 * u_a;
            entree.b = (u_b * 2.0 - 1.0) * 0.35;
            entree.c = (u_c * 2.0 - 1.0) * 0.35;
            entree.d = (u_d * 2.0 - 1.0) * 0.25;
            let log_min = cognition.tau_eligibilite_min.ln();
            let log_max = cognition.tau_eligibilite_max.ln();
            entree.tau_eligibilite = (log_min + u_tau * (log_max - log_min))
                .exp()
                .clamp(cognition.tau_eligibilite_min, cognition.tau_eligibilite_max);
        } else if cognition.proba_figer_synapse_plastique > 0.0
            && tirer(g, cognition.proba_figer_synapse_plastique)
        {
            // Re-fige proprement une synapse déjà plastique en réflexe inné
            // (`eta = 0`) afin d'éviter la saturation à ~99 % de plasticité.
            entree.eta = 0.0;
        } else {
            // Perturbation douce d'une synapse déjà plastique (peut retomber à 0
            // pour re-figer un circuit désormais stabilisé).
            entree.eta = (entree.eta + gaussienne(g, 0.12)).clamp(0.0, 1.0);
            entree.a = (entree.a + gaussienne(g, 0.18)).clamp(-1.0, 1.0);
            entree.b = (entree.b + gaussienne(g, 0.12)).clamp(-1.0, 1.0);
            entree.c = (entree.c + gaussienne(g, 0.12)).clamp(-1.0, 1.0);
            entree.d = (entree.d + gaussienne(g, 0.10)).clamp(-1.0, 1.0);
            let log_tau = entree.tau_eligibilite.max(0.05).ln() + gaussienne(g, 0.35);
            entree.tau_eligibilite = log_tau
                .exp()
                .clamp(cognition.tau_eligibilite_min, cognition.tau_eligibilite_max);
        }
    }

    // Purge les règles figées (`eta <= 1e-4`) ou orphelines (sur câbles inactifs ou absents),
    // ordre déterministe garanti par BTreeMap.
    genome.regles_plasticite = table
        .into_iter()
        .filter(|(cle, pl)| pl.est_active() && cables_actifs_presents.contains(cle))
        .map(|((source, cible), plasticite)| ReglePlasticiteCable {
            source,
            cible,
            plasticite,
        })
        .collect();

    // 3. Neurones cachés neuromodulateurs internes (bascule on/off, max 2).
    let ids_caches: BTreeSet<u32> = genome.neurones_caches.iter().map(|n| n.id).collect();
    genome
        .modulateurs_internes
        .retain(|id| ids_caches.contains(id));
    if !genome.neurones_caches.is_empty() && tirer(g, cognition.proba_basculer_modulateur) {
        let rang = choisir(g, genome.neurones_caches.len());
        let id_choisi = genome.neurones_caches[rang].id;
        if let Some(pos) = genome
            .modulateurs_internes
            .iter()
            .position(|&id| id == id_choisi)
        {
            genome.modulateurs_internes.remove(pos);
        } else if genome.modulateurs_internes.len() < MODULATEURS_INTERNES_MAX {
            genome.modulateurs_internes.push(id_choisi);
            genome.modulateurs_internes.sort_unstable();
            genome.modulateurs_internes.dedup();
        }
    }
}

/// Mute le gène `venin` lorsque `ecologie.actif` (étape 10c). Inactif par
/// défaut : aucun tirage aléatoire consommé sinon.
pub fn muter_ecologie(
    genome: &mut Genome,
    ecologie: &crate::ecologie::ConfigEcologie,
    g: &mut Generateur,
) {
    if ecologie.actif && tirer(g, ecologie.proba_perturber_venin) {
        let bruit = gaussienne(g, ecologie.ecart_type_venin);
        genome.venin = (genome.venin + bruit).clamp(0.0, 1.0);
    }
}

/// Mute doucement les traits morphologiques héritables (`Genome::morphologie`)
/// avec un générateur dédié afin de ne jamais perturber le flux aléatoire
/// physique ni les empreintes historiques.
pub fn muter_morphologie(
    genome: &mut Genome,
    fondateur: u64,
    ilot_origine: u16,
    g: &mut Generateur,
) {
    let mut m = genome.morphologie.resolue(fondateur, ilot_origine, genome);
    if tirer(g, 0.14) {
        m.elancement = (m.elancement + gaussienne(g, 0.08)).clamp(0.0, 1.0);
    }
    if tirer(g, 0.14) {
        m.longueur_cou = (m.longueur_cou + gaussienne(g, 0.08)).clamp(0.0, 1.0);
    }
    if tirer(g, 0.14) {
        m.longueur_queue = (m.longueur_queue + gaussienne(g, 0.09)).clamp(0.0, 1.0);
    }
    if tirer(g, 0.12) {
        m.segmentation = (m.segmentation + gaussienne(g, 0.08)).clamp(0.0, 1.0);
    }
    if tirer(g, 0.18) {
        m.teinte = (m.teinte + gaussienne(g, 0.04)).rem_euclid(1.0);
    }
    // Transitions discrètes lentes (conservent l'identité d'espèce sur de nombreuses générations).
    if tirer(g, 0.025) {
        let delta: i8 = if tirer(g, 0.5) { 1 } else { -1 };
        m.paires_pattes = (m.paires_pattes as i8 + delta).clamp(0, 4) as u8;
    }
    if tirer(g, 0.025) {
        m.type_bouche = choisir(g, 4) as u8;
    }
    if tirer(g, 0.03) {
        m.motif = choisir(g, 4) as u8;
    }
    m.personnalisee = true;
    genome.morphologie = m;
}

/// Mute la constante de temps `τ` de chaque neurone caché (étape 7b, CTRNN) :
/// bruit multiplicatif log-normal `tau *= exp(N(0, ecart_type_log_tau))`,
/// borné à `[tau_min ; tau_max]`. Un neurone hérité sans `τ` (`<= 0`) repart
/// doucement depuis `tau_min` afin de ne pas casser un réflexe existant.
fn perturber_taus(genome: &mut Genome, v: &ConfigVieInterieure, g: &mut Generateur) {
    for n in &mut genome.neurones_caches {
        if tirer(g, v.proba_perturber_tau) {
            let base = if n.tau <= 0.0 { v.tau_min } else { n.tau };
            let facteur = gaussienne(g, v.ecart_type_log_tau).exp();
            n.tau = (base * facteur).clamp(v.tau_min, v.tau_max);
        }
    }
}

/// 9 à 12. Mutations de la mâchoire et du régime (prédation active).
/// Bruit gaussien borné : `ecart_type_machoire × (max − min)` pour la
/// taille, `ecart_type_regime` pour le régime.
fn muter_predation(genome: &mut Genome, p: &ConfigPredation, g: &mut Generateur) {
    if let Some(machoire) = &mut genome.machoire
        && tirer(g, p.proba_perturber_machoire)
    {
        let etendue = TAILLE_MACHOIRE_MAX - TAILLE_MACHOIRE_MIN;
        let bruit = gaussienne(g, p.ecart_type_machoire * etendue);
        machoire.taille = (machoire.taille + bruit).clamp(TAILLE_MACHOIRE_MIN, TAILLE_MACHOIRE_MAX);
    }
    if tirer(g, p.proba_perturber_regime) {
        let bruit = gaussienne(g, p.ecart_type_regime);
        genome.regime = (genome.regime + bruit).clamp(REGIME_MIN, REGIME_MAX);
    }
    if genome.machoire.is_none() && tirer(g, p.proba_ajouter_machoire) {
        let taille = uniforme(g, TAILLE_MACHOIRE_MIN, TAILLE_MACHOIRE_MAX);
        genome.machoire = Some(Machoire { taille });
    } else if genome.machoire.is_some() && tirer(g, p.proba_retirer_machoire) {
        genome.machoire = None;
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
        let pmax = e.portee_oeil_max.clamp(PORTEE_MIN, PORTEE_MAX);
        perturber(&mut paire.portee, PORTEE_MIN, pmax);
    }
    perturber(&mut genome.paire_deplaceurs.force, FORCE_MIN, FORCE_MAX);
}

/// 2. Pour chaque câble (actif ou non) : bruit gaussien sur le poids avec la
///    probabilité `proba_perturber_poids`, puis nouveau poids uniforme avec
///    la probabilité `proba_remplacer_poids`.
fn perturber_poids(genome: &mut Genome, e: &ConfigEvolution, g: &mut Generateur) {
    if genome.taux_mutation_modules.is_empty() {
        for cable in &mut genome.cables {
            if tirer(g, e.proba_perturber_poids) {
                cable.poids += gaussienne(g, e.ecart_type_poids);
            }
            if tirer(g, e.proba_remplacer_poids) {
                let max = e.poids_remplacement_max;
                cable.poids = uniforme(g, -max, max);
            }
        }
    } else {
        let facteurs: Vec<f32> = genome
            .cables
            .iter()
            .map(|c| genome.facteur_mutation_cable(c))
            .collect();
        for (cable, f) in genome.cables.iter_mut().zip(facteurs) {
            let p_pert = (e.proba_perturber_poids * f).clamp(0.0, 1.0);
            if tirer(g, p_pert) {
                cable.poids += gaussienne(g, e.ecart_type_poids * f);
            }
            let p_remp = (e.proba_remplacer_poids * f).clamp(0.0, 1.0);
            if tirer(g, p_remp) {
                let max = e.poids_remplacement_max;
                cable.poids = uniforme(g, -max, max);
            }
        }
    }
}

/// 3. Bruit gaussien sur le biais de chaque neurone (sorties, puis cachés),
///    avec la probabilité `proba_perturber_biais`.
fn perturber_biais(genome: &mut Genome, e: &ConfigEvolution, g: &mut Generateur) {
    if genome.taux_mutation_modules.is_empty() {
        let biais = genome
            .biais_sorties
            .iter_mut()
            .chain(genome.neurones_caches.iter_mut().map(|n| &mut n.biais));
        for b in biais {
            if tirer(g, e.proba_perturber_biais) {
                *b += gaussienne(g, e.ecart_type_biais);
            }
        }
    } else {
        for b in &mut genome.biais_sorties {
            if tirer(g, e.proba_perturber_biais) {
                *b += gaussienne(g, e.ecart_type_biais);
            }
        }
        let facteurs: Vec<f32> = genome
            .neurones_caches
            .iter()
            .map(|n| genome.facteur_mutation_cache(n.id))
            .collect();
        for (n, f) in genome.neurones_caches.iter_mut().zip(facteurs) {
            let p = (e.proba_perturber_biais * f).clamp(0.0, 1.0);
            if tirer(g, p) {
                n.biais += gaussienne(g, e.ecart_type_biais * f);
            }
        }
    }
}

/// 4. Nouvelle paire d'yeux, à la fin de la liste : angle, demi-angle et
///    portée tirés uniformément dans leurs bornes ; aucun câble.
pub fn ajouter_paire_yeux(genome: &mut Genome, g: &mut Generateur) {
    let id = genome.nouvel_identifiant();
    let angle = uniforme(g, ANGLE_OEIL_MIN, ANGLE_OEIL_MAX);
    let demi_angle = uniforme(g, DEMI_ANGLE_MIN, DEMI_ANGLE_MAX);
    let portee = uniforme(g, PORTEE_MIN, 25.0);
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
    if !genome.regles_plasticite.is_empty() {
        genome
            .regles_plasticite
            .retain(|r| !matches!(r.source, RefNeurone::Entree { paire, .. } if paire == id));
    }
}

/// 6. Relie deux neurones qui ne l'étaient pas (dans aucun sens), sans
///    créer de cycle : source parmi les entrées et les cachés, cible parmi
///    les cachés et les sorties, poids uniforme dans
///    `[-poids_max, +poids_max]`. Jusqu'à `ESSAIS_AJOUT_CABLE` paires sont
///    tirées ; renvoie `false` si aucune ne convient.
pub fn ajouter_cable(
    genome: &mut Genome,
    poids_max: f32,
    nombre_canaux: usize,
    g: &mut Generateur,
) -> bool {
    ajouter_cable_avec_internes(genome, poids_max, nombre_canaux, 0, g)
}

/// Comme [`ajouter_cable`], en incluant les `nb_internes` entrées internes
/// dans les sources candidates (étape 7a).
pub fn ajouter_cable_avec_internes(
    genome: &mut Genome,
    poids_max: f32,
    nombre_canaux: usize,
    nb_internes: usize,
    g: &mut Generateur,
) -> bool {
    ajouter_cable_complet(genome, poids_max, nombre_canaux, nb_internes, false, g)
}

/// Ajout de câble équilibré en mode CTRNN (correctif post-7b) :
/// - décide d'abord avec la probabilité `proba_cable_recurrent` si le nouveau
///   câble est récurrent (`cache → cache`, indépendamment du nombre de neurones
///   cachés, ce qui supprime le biais quadratique `K²` responsable du gonflement) ;
/// - un nouveau câble récurrent reçoit un poids initial doux dans
///   `[-poids_recurrent_max ; +poids_recurrent_max]` pour ne pas déstabiliser
///   un cerveau fonctionnel dès son apparition ;
/// - sinon, ajoute un câble non récurrent (entrée/interne → caché/sortie ou
///   caché → sortie) de poids dans `[-poids_max ; +poids_max]`.
pub fn ajouter_cable_ctrnn(
    genome: &mut Genome,
    poids_max: f32,
    poids_recurrent_max: f32,
    proba_cable_recurrent: f32,
    nombre_canaux: usize,
    nb_internes: usize,
    g: &mut Generateur,
) -> bool {
    ajouter_cable_ctrnn_options(
        genome,
        poids_max,
        poids_recurrent_max,
        proba_cable_recurrent,
        OptionsCerveau {
            nombre_canaux,
            nb_internes_vie: nb_internes,
            recurrent: true,
            ..OptionsCerveau::default()
        },
        g,
    )
}

fn ajouter_cable_ctrnn_options(
    genome: &mut Genome,
    poids_max: f32,
    poids_recurrent_max: f32,
    proba_cable_recurrent: f32,
    opt: OptionsCerveau,
    g: &mut Generateur,
) -> bool {
    let caches = genome.caches();
    let relies: BTreeSet<(RefNeurone, RefNeurone)> =
        genome.cables.iter().map(|c| (c.source, c.cible)).collect();
    let veut_recurrent = !caches.is_empty() && tirer(g, proba_cable_recurrent);
    if veut_recurrent {
        for _ in 0..ESSAIS_AJOUT_CABLE {
            let source = caches[choisir(g, caches.len())];
            let cible = caches[choisir(g, caches.len())];
            if relies.contains(&(source, cible)) {
                continue;
            }
            let poids = uniforme(g, -poids_recurrent_max, poids_recurrent_max);
            genome.cables.push(CableGene {
                source,
                cible,
                poids,
                actif: true,
            });
            return true;
        }
        return false;
    }
    let mut sources = genome.entrees_avec_options(opt);
    sources.extend(&caches);
    let mut cibles = caches;
    cibles.extend(Genome::sorties());
    if opt.avec_cri {
        cibles.push(RefNeurone::Cri);
    }
    if opt.avec_niche {
        cibles.push(RefNeurone::Niche);
    }
    if opt.avec_culture {
        cibles.push(RefNeurone::SignalA);
        cibles.push(RefNeurone::SignalB);
        if opt.avec_spectre_vocal {
            cibles.push(RefNeurone::VocalBande0);
            cibles.push(RefNeurone::VocalBande1);
            cibles.push(RefNeurone::VocalBande2);
        }
    }
    if opt.avec_outils {
        cibles.push(RefNeurone::ActionOutil);
    }
    if opt.avec_memoire_rapide {
        cibles.push(RefNeurone::MemoirePorte);
        cibles.push(RefNeurone::MemoireValEcrire0);
        cibles.push(RefNeurone::MemoireValEcrire1);
    }
    if opt.avec_objets_physiques {
        cibles.push(RefNeurone::Prehension);
        cibles.push(RefNeurone::Impulsion);
        cibles.push(RefNeurone::Liaison);
    }
    for _ in 0..ESSAIS_AJOUT_CABLE {
        let source = sources[choisir(g, sources.len())];
        let cible = cibles[choisir(g, cibles.len())];
        if (matches!(source, RefNeurone::Cache { .. }) && matches!(cible, RefNeurone::Cache { .. }))
            || relies.contains(&(source, cible))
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

/// Variante complète de [`ajouter_cable`] : quand `recurrent` est vrai (étape
/// 7b, CTRNN), les cycles et auto-boucles entre neurones cachés sont autorisés
/// (seuls les doublons orientés `(source, cible)` sont évités).
pub fn ajouter_cable_complet(
    genome: &mut Genome,
    poids_max: f32,
    nombre_canaux: usize,
    nb_internes: usize,
    recurrent: bool,
    g: &mut Generateur,
) -> bool {
    ajouter_cable_complet_options(
        genome,
        poids_max,
        OptionsCerveau {
            nombre_canaux,
            nb_internes_vie: nb_internes,
            recurrent,
            ..OptionsCerveau::default()
        },
        g,
    )
}

fn ajouter_cable_complet_options(
    genome: &mut Genome,
    poids_max: f32,
    opt: OptionsCerveau,
    g: &mut Generateur,
) -> bool {
    let caches = genome.caches();
    let mut sources = genome.entrees_avec_options(opt);
    sources.extend(&caches);
    let mut cibles = caches;
    cibles.extend(Genome::sorties());
    if opt.avec_cri {
        cibles.push(RefNeurone::Cri);
    }
    if opt.avec_niche {
        cibles.push(RefNeurone::Niche);
    }
    if opt.avec_culture {
        cibles.push(RefNeurone::SignalA);
        cibles.push(RefNeurone::SignalB);
        if opt.avec_spectre_vocal {
            cibles.push(RefNeurone::VocalBande0);
            cibles.push(RefNeurone::VocalBande1);
            cibles.push(RefNeurone::VocalBande2);
        }
    }
    if opt.avec_outils {
        cibles.push(RefNeurone::ActionOutil);
    }
    if opt.avec_memoire_rapide {
        cibles.push(RefNeurone::MemoirePorte);
        cibles.push(RefNeurone::MemoireValEcrire0);
        cibles.push(RefNeurone::MemoireValEcrire1);
    }
    if opt.avec_objets_physiques {
        cibles.push(RefNeurone::Prehension);
        cibles.push(RefNeurone::Impulsion);
        cibles.push(RefNeurone::Liaison);
    }
    let recurrent = opt.recurrent;
    // Cibles de chaque neurone (tous câbles), pour la recherche de cycle hors CTRNN.
    let mut suivants: BTreeMap<RefNeurone, Vec<RefNeurone>> = BTreeMap::new();
    let mut relies: BTreeSet<(RefNeurone, RefNeurone)> = BTreeSet::new();
    for c in &genome.cables {
        relies.insert((c.source, c.cible));
        if !recurrent {
            suivants.entry(c.source).or_default().push(c.cible);
            relies.insert((c.cible, c.source));
        }
    }
    for _ in 0..ESSAIS_AJOUT_CABLE {
        let source = sources[choisir(g, sources.len())];
        let cible = cibles[choisir(g, cibles.len())];
        let interdit = if recurrent {
            relies.contains(&(source, cible))
        } else {
            source == cible
                || relies.contains(&(source, cible))
                || chemin_existe(&suivants, cible, source)
        };
        if interdit {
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
    inserer_neurone_avec_tau(genome, None, g)
}

fn inserer_neurone_avec_tau(genome: &mut Genome, tau: Option<f32>, g: &mut Generateur) -> bool {
    let actifs = cables_actifs(genome);
    if actifs.is_empty() {
        return false;
    }
    let i = actifs[choisir(g, actifs.len())];
    let ancien = genome.cables[i];
    genome.cables[i].actif = false;
    let id = genome.nouvel_identifiant();
    genome.neurones_caches.push(NeuroneCache {
        id,
        biais: 0.0,
        tau: tau.unwrap_or(0.0),
    });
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

/// Purge proprement les câbles inactifs (`!actif`, jamais réactivés) ainsi que
/// toutes les règles de plasticité locale (`regles_plasticite`) figées,
/// orphelines (pointant vers un câble inactif ou absent) ou en doublon
/// (conserve la dernière occurrence, comme `BTreeMap`).
///
/// 100 % déterministe, sans aucun tirage aléatoire ; maintient le génome valide.
pub fn purger_cables_et_regles_morts(genome: &mut Genome) {
    genome.cables.retain(|c| c.actif);
    if !genome.regles_plasticite.is_empty() {
        let cables_actifs: BTreeSet<(RefNeurone, RefNeurone)> =
            genome.cables.iter().map(|c| (c.source, c.cible)).collect();
        let mut dedup: BTreeMap<(RefNeurone, RefNeurone), PlasticiteLocale> = BTreeMap::new();
        for r in &genome.regles_plasticite {
            let cle = (r.source, r.cible);
            if r.plasticite.est_active() && cables_actifs.contains(&cle) {
                dedup.insert(cle, r.plasticite);
            }
        }
        genome.regles_plasticite = dedup
            .into_iter()
            .map(|((source, cible), plasticite)| ReglePlasticiteCable {
                source,
                cible,
                plasticite,
            })
            .collect();
    }
}

/// Supprime les neurones cachés qui ne sont reliés à aucun câble actif (ainsi
/// que leurs références dans `modulateurs_internes` / `modules_caches`), puis
/// purge les câbles inactifs et règles de plasticité orphelines afin d'éviter
/// l'accumulation neutre de gènes fantômes au fil des milliers de générations.
pub fn elaguer_neurones_orphelins(genome: &mut Genome) {
    let mut utilises = BTreeSet::new();
    if !genome.neurones_caches.is_empty() {
        for cable in &genome.cables {
            if !cable.actif {
                continue;
            }
            if let RefNeurone::Cache { id } = cable.source {
                utilises.insert(id);
            }
            if let RefNeurone::Cache { id } = cable.cible {
                utilises.insert(id);
            }
        }
        if utilises.len() < genome.neurones_caches.len() {
            genome.neurones_caches.retain(|n| utilises.contains(&n.id));
        }
    }
    if !genome.modulateurs_internes.is_empty() {
        genome
            .modulateurs_internes
            .retain(|id| utilises.contains(id));
    }
    if !genome.modules_caches.is_empty() {
        genome
            .modules_caches
            .retain(|(id, _)| utilises.contains(id));
    }
    purger_cables_et_regles_morts(genome);
}

/// Renvoie l'image miroir bilatérale d'une référence neuronale ainsi que le
/// facteur de signe (`+1.0` ou `-1.0`) associé :
/// - un œil ou un déplaceur échange `Gauche ↔ Droite` (`+1.0`) ;
/// - une entrée d'angle relatif (`CapNid`, `CapSignal`) conserve son entrée
///   mais inverse son signe (`-1.0`) car gauche/droite y sont opposés ;
/// - toute autre référence scalaire ou cachée reste inchangée (`+1.0`).
fn miroir_neurone(r: RefNeurone) -> (RefNeurone, f32) {
    match r {
        RefNeurone::Entree { paire, cote, canal } => (
            RefNeurone::Entree {
                paire,
                cote: cote.oppose(),
                canal,
            },
            1.0,
        ),
        RefNeurone::Sortie { cote } => (
            RefNeurone::Sortie {
                cote: cote.oppose(),
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat:
                EtatInterne::CapNid
                | EtatInterne::CapSignal
                | EtatInterne::CapOutil
                | EtatInterne::CapCoque,
        } => (r, -1.0),
        RefNeurone::Interne {
            etat: EtatInterne::EcouteAGauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::EcouteADroite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::EcouteADroite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::EcouteAGauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::EcouteBGauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::EcouteBDroite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::EcouteBDroite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::EcouteBGauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::ReputationGauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::ReputationDroite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::ReputationDroite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::ReputationGauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::OutilGauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::OutilDroite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::OutilDroite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::OutilGauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::CoqueGauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::CoqueDroite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::CoqueDroite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::CoqueGauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::MemoireGauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::MemoireDroite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::ObjPhysGauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::ObjPhysDroite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::ObjPhysDroite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::ObjPhysGauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::ObjLourdGauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::ObjLourdDroite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::ObjLourdDroite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::ObjLourdGauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::VocalBande0Gauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::VocalBande0Droite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::VocalBande0Droite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::VocalBande0Gauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::VocalBande1Gauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::VocalBande1Droite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::VocalBande1Droite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::VocalBande1Gauche,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::VocalBande2Gauche,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::VocalBande2Droite,
            },
            1.0,
        ),
        RefNeurone::Interne {
            etat: EtatInterne::VocalBande2Droite,
        } => (
            RefNeurone::Interne {
                etat: EtatInterne::VocalBande2Gauche,
            },
            1.0,
        ),
        _ => (r, 1.0),
    }
}

/// Vrai si cette référence neuronale porte une latéralité (œil, déplaceur,
/// capteur stéréo) ou un signe directionnel gauche/droite (`CapNid`, `CapSignal`).
fn est_neurone_lateral_ou_directionnel(r: RefNeurone) -> bool {
    matches!(
        r,
        RefNeurone::Entree { .. }
            | RefNeurone::Sortie { .. }
            | RefNeurone::Interne {
                etat: EtatInterne::CapNid
                    | EtatInterne::CapSignal
                    | EtatInterne::CapOutil
                    | EtatInterne::CapCoque
                    | EtatInterne::EcouteAGauche
                    | EtatInterne::EcouteADroite
                    | EtatInterne::EcouteBGauche
                    | EtatInterne::EcouteBDroite
                    | EtatInterne::ReputationGauche
                    | EtatInterne::ReputationDroite
                    | EtatInterne::OutilGauche
                    | EtatInterne::OutilDroite
                    | EtatInterne::CoqueGauche
                    | EtatInterne::CoqueDroite
                    | EtatInterne::MemoireGauche
                    | EtatInterne::MemoireDroite
                    | EtatInterne::ObjPhysGauche
                    | EtatInterne::ObjPhysDroite
                    | EtatInterne::ObjLourdGauche
                    | EtatInterne::ObjLourdDroite
                    | EtatInterne::VocalBande0Gauche
                    | EtatInterne::VocalBande0Droite
                    | EtatInterne::VocalBande1Gauche
                    | EtatInterne::VocalBande1Droite
                    | EtatInterne::VocalBande2Gauche
                    | EtatInterne::VocalBande2Droite
            }
    )
}

/// Mutation structurelle agnostique de **symétrie bilatérale** (étape 14a).
///
/// Exploite la symétrie gauche/droite du corps pour créer :
/// - soit le **neurone caché jumeau** d'un neurone caché connecté à des
///   entrées/sorties latérales ou directionnelles (en inversant `Gauche ↔ Droite`
///   et le signe de `CapSignal`/`CapNid`) ;
/// - soit le **câble miroir** manquant d'un câble actif asymétrique.
///
/// Respecte strictement le déterminisme et l'absence de cycle hors CTRNN.
pub fn symetriser_circuit(genome: &mut Genome, recurrent: bool, g: &mut Generateur) -> bool {
    let mut existants: BTreeSet<(RefNeurone, RefNeurone)> = BTreeSet::new();
    let mut suivants: BTreeMap<RefNeurone, Vec<RefNeurone>> = BTreeMap::new();
    for c in &genome.cables {
        existants.insert((c.source, c.cible));
        if !recurrent {
            suivants.entry(c.source).or_default().push(c.cible);
        }
    }

    // Candidats A : neurones cachés actifs reliés à au moins un neurone latéral/directionnel.
    let mut candidats_caches: Vec<usize> = Vec::new();
    if genome.neurones_caches.len() < MAX_NEURONES_CACHES_MODULAIRE {
        for (idx, nc) in genome.neurones_caches.iter().enumerate() {
            let ref_h = RefNeurone::Cache { id: nc.id };
            let mut a_entrant = false;
            let mut a_sortant = false;
            let mut a_lateral = false;
            for c in &genome.cables {
                if !c.actif {
                    continue;
                }
                if c.cible == ref_h {
                    a_entrant = true;
                    if est_neurone_lateral_ou_directionnel(c.source) {
                        a_lateral = true;
                    }
                }
                if c.source == ref_h {
                    a_sortant = true;
                    if est_neurone_lateral_ou_directionnel(c.cible) {
                        a_lateral = true;
                    }
                }
            }
            if a_entrant && a_sortant && a_lateral {
                candidats_caches.push(idx);
            }
        }
    }

    // Candidats B : câbles actifs directs (sans neurone caché) dont le miroir
    // bilatéral n'existe pas encore (ex. réflexe `Oeil G → Moteur D`).
    let mut candidats_cables: Vec<(RefNeurone, RefNeurone, f32)> = Vec::new();
    for c in &genome.cables {
        if !c.actif
            || matches!(c.source, RefNeurone::Cache { .. })
            || matches!(c.cible, RefNeurone::Cache { .. })
        {
            continue;
        }
        let (src_m, s1) = miroir_neurone(c.source);
        let (dst_m, s2) = miroir_neurone(c.cible);
        if (src_m, dst_m) == (c.source, c.cible) || existants.contains(&(src_m, dst_m)) {
            continue;
        }
        if !recurrent && (src_m == dst_m || chemin_existe(&suivants, dst_m, src_m)) {
            continue;
        }
        candidats_cables.push((src_m, dst_m, c.poids * s1 * s2));
    }

    let choisir_cache = match (candidats_caches.is_empty(), candidats_cables.is_empty()) {
        (true, true) => return false,
        (false, true) => true,
        (true, false) => false,
        (false, false) => tirer(g, 0.5),
    };

    if choisir_cache {
        let idx = candidats_caches[choisir(g, candidats_caches.len())];
        let orig = genome.neurones_caches[idx];
        let ref_orig = RefNeurone::Cache { id: orig.id };
        let id_miroir = genome.nouvel_identifiant();
        let ref_miroir = RefNeurone::Cache { id: id_miroir };

        let mut nouveaux_cables: Vec<CableGene> = Vec::new();
        let mut ajoutes: BTreeSet<(RefNeurone, RefNeurone)> = BTreeSet::new();

        for c in &genome.cables {
            if !c.actif {
                continue;
            }
            let candidat = if c.source == ref_orig && c.cible == ref_orig {
                if recurrent {
                    Some((ref_miroir, ref_miroir, c.poids))
                } else {
                    None
                }
            } else if c.cible == ref_orig {
                let (src_m, s) = miroir_neurone(c.source);
                Some((src_m, ref_miroir, c.poids * s))
            } else if c.source == ref_orig {
                let (dst_m, s) = miroir_neurone(c.cible);
                Some((ref_miroir, dst_m, c.poids * s))
            } else {
                None
            };
            if let Some((src, dst, poids)) = candidat {
                if !ajoutes.insert((src, dst)) || existants.contains(&(src, dst)) {
                    continue;
                }
                if !recurrent && (src == dst || chemin_existe(&suivants, dst, src)) {
                    continue;
                }
                if !recurrent {
                    suivants.entry(src).or_default().push(dst);
                }
                nouveaux_cables.push(CableGene {
                    source: src,
                    cible: dst,
                    poids,
                    actif: true,
                });
            }
        }

        if nouveaux_cables.is_empty() {
            return false;
        }
        genome.neurones_caches.push(NeuroneCache {
            id: id_miroir,
            biais: orig.biais,
            tau: orig.tau,
        });
        // Propager les règles de plasticité locale V2.1 au circuit miroir (si présentes).
        if !genome.regles_plasticite.is_empty() {
            let mut regles_ajoutees = Vec::new();
            for nc in &nouveaux_cables {
                let cle_orig = if nc.source == ref_miroir && nc.cible == ref_miroir {
                    (ref_orig, ref_orig)
                } else if nc.cible == ref_miroir {
                    (miroir_neurone(nc.source).0, ref_orig)
                } else {
                    (ref_orig, miroir_neurone(nc.cible).0)
                };
                if let Some(r) = genome
                    .regles_plasticite
                    .iter()
                    .find(|r| (r.source, r.cible) == cle_orig)
                {
                    regles_ajoutees.push(ReglePlasticiteCable {
                        source: nc.source,
                        cible: nc.cible,
                        plasticite: r.plasticite,
                    });
                }
            }
            genome.regles_plasticite.extend(regles_ajoutees);
        }
        genome.cables.extend(nouveaux_cables);
        true
    } else {
        let (src_m, dst_m, poids) = candidats_cables[choisir(g, candidats_cables.len())];
        if !genome.regles_plasticite.is_empty() {
            let cle_orig = (miroir_neurone(src_m).0, miroir_neurone(dst_m).0);
            if let Some(r) = genome
                .regles_plasticite
                .iter()
                .find(|r| (r.source, r.cible) == cle_orig)
                .copied()
            {
                genome.regles_plasticite.push(ReglePlasticiteCable {
                    source: src_m,
                    cible: dst_m,
                    plasticite: r.plasticite,
                });
            }
        }
        genome.cables.push(CableGene {
            source: src_m,
            cible: dst_m,
            poids,
            actif: true,
        });
        true
    }
}

/// Mutation structurelle agnostique de **duplication de module neuronal**
/// (étape 14a, *gene duplication & divergence*).
///
/// Sélectionne un neurone caché actif possédant au moins un câble entrant et un
/// câble sortant, crée un clone `h'` (même `tau`, biais légèrement perturbé) et
/// recopie ses câbles incidents avec un faible bruit gaussien (`σ = 0,15`) pour
/// permettre une spécialisation progressive (ex. différencier deux signaux ou
/// deux sous-comportements).
pub fn dupliquer_module(genome: &mut Genome, recurrent: bool, g: &mut Generateur) -> bool {
    if genome.neurones_caches.len() >= MAX_NEURONES_CACHES_MODULAIRE {
        return false;
    }
    let mut candidats: Vec<usize> = Vec::new();
    for (idx, nc) in genome.neurones_caches.iter().enumerate() {
        let ref_h = RefNeurone::Cache { id: nc.id };
        let mut a_entrant = false;
        let mut a_sortant = false;
        for c in &genome.cables {
            if !c.actif {
                continue;
            }
            if c.cible == ref_h && c.source != ref_h {
                a_entrant = true;
            }
            if c.source == ref_h && c.cible != ref_h {
                a_sortant = true;
            }
        }
        if a_entrant && a_sortant {
            candidats.push(idx);
        }
    }
    if candidats.is_empty() {
        return false;
    }

    let idx = candidats[choisir(g, candidats.len())];
    let orig = genome.neurones_caches[idx];
    let ref_orig = RefNeurone::Cache { id: orig.id };
    let id_dup = genome.nouvel_identifiant();
    let ref_dup = RefNeurone::Cache { id: id_dup };

    let biais_dup = orig.biais + gaussienne(g, 0.05);
    let mut nouveaux_cables: Vec<CableGene> = Vec::new();
    for c in &genome.cables {
        if !c.actif {
            continue;
        }
        let (src, dst) = if c.source == ref_orig && c.cible == ref_orig {
            if recurrent {
                (ref_dup, ref_dup)
            } else {
                continue;
            }
        } else if c.cible == ref_orig {
            (c.source, ref_dup)
        } else if c.source == ref_orig {
            (ref_dup, c.cible)
        } else {
            continue;
        };
        let poids_dup = c.poids + gaussienne(g, 0.15);
        nouveaux_cables.push(CableGene {
            source: src,
            cible: dst,
            poids: poids_dup,
            actif: true,
        });
    }

    if nouveaux_cables.is_empty() {
        return false;
    }
    genome.neurones_caches.push(NeuroneCache {
        id: id_dup,
        biais: biais_dup,
        tau: orig.tau,
    });
    if !genome.regles_plasticite.is_empty() {
        let mut regles_ajoutees = Vec::new();
        for nc in &nouveaux_cables {
            let cle_orig = if nc.source == ref_dup && nc.cible == ref_dup {
                (ref_orig, ref_orig)
            } else if nc.cible == ref_dup {
                (nc.source, ref_orig)
            } else {
                (ref_orig, nc.cible)
            };
            if let Some(r) = genome
                .regles_plasticite
                .iter()
                .find(|r| (r.source, r.cible) == cle_orig)
            {
                regles_ajoutees.push(ReglePlasticiteCable {
                    source: nc.source,
                    cible: nc.cible,
                    plasticite: r.plasticite,
                });
            }
        }
        genome.regles_plasticite.extend(regles_ajoutees);
    }
    genome.cables.extend(nouveaux_cables);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigCreatures;
    use crate::genome::Cote;

    #[test]
    fn elagage_supprime_neurones_caches_orphelins_uniquement() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        let id_actif = genome.nouvel_identifiant();
        let id_orphelin = genome.nouvel_identifiant();
        genome.neurones_caches.push(NeuroneCache {
            id: id_actif,
            biais: 0.0,
            tau: 1.0,
        });
        genome.neurones_caches.push(NeuroneCache {
            id: id_orphelin,
            biais: 0.0,
            tau: 1.0,
        });
        let paire0 = genome.paires_yeux[0].id;
        genome.cables.push(CableGene {
            source: RefNeurone::Entree {
                paire: paire0,
                cote: Cote::Gauche,
                canal: 0,
            },
            cible: RefNeurone::Cache { id: id_actif },
            poids: 0.5,
            actif: true,
        });
        genome.cables.push(CableGene {
            source: RefNeurone::Entree {
                paire: paire0,
                cote: Cote::Gauche,
                canal: 0,
            },
            cible: RefNeurone::Cache { id: id_orphelin },
            poids: 0.5,
            actif: false,
        });
        elaguer_neurones_orphelins(&mut genome);
        assert_eq!(genome.neurones_caches.len(), 1);
        assert_eq!(genome.neurones_caches[0].id, id_actif);
        genome.valider().unwrap();
    }
    use crate::organes::TypeOrgane;
    use crate::rng;

    /// Applique `nombre` mutations successives au génome de départ (graine
    /// `graine`) et vérifie le génome après **chacune** : bornes,
    /// références, cerveau sans cycle, entrées et sorties cohérentes avec
    /// le corps, cerveau évaluable. Renvoie le génome final et les nombres
    /// de paires d'yeux rencontrés.
    fn mutations_successives(
        graine: u64,
        nombre: u32,
        predation: &ConfigPredation,
    ) -> (Genome, BTreeSet<usize>) {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution::default();
        let mut g = rng::creer(graine);
        let mut genome = Genome::depart(&c, &mut g);
        let mut paires_vues = BTreeSet::new();
        for i in 0..nombre {
            muter(&mut genome, &e, predation, &mut g);
            genome
                .valider()
                .unwrap_or_else(|erreur| panic!("après la mutation {i} : {erreur}"));
            paires_vues.insert(genome.paires_yeux.len());
            if i % 100 == 0 {
                let p = genome.phenotype(&c, predation).unwrap();
                let entrees = p.plan.nombre(TypeOrgane::Oeil) * predation.nombre_canaux();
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
            let (genome, paires) = mutations_successives(graine, 1000, &ConfigPredation::default());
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
        let (genome, paires_vues) = mutations_successives(11, 10_000, &ConfigPredation::default());
        assert!(!genome.neurones_caches.is_empty());
        assert_eq!(paires_vues.len(), 3);
    }

    /// Avec la prédation : 10 lignées de 1 000 mutations restent valides,
    /// et les mâchoires apparaissent, disparaissent, et les câbles partent
    /// aussi des canaux « petite créature » et « danger ».
    #[test]
    fn avec_la_predation_dix_mille_mutations_gardent_le_genome_valide() {
        let predation = ConfigPredation {
            actif: true,
            // Plus fréquent qu'en vrai, pour voir chaque mutation souvent.
            proba_ajouter_machoire: 0.1,
            proba_retirer_machoire: 0.1,
            ..Default::default()
        };
        let (mut avec_machoire, mut sans_machoire, mut regimes) = (0, 0, 0);
        let mut canaux_vus = BTreeSet::new();
        for graine in 1..=10 {
            let (genome, _) = mutations_successives(graine, 1000, &predation);
            if genome.machoire.is_some() {
                avec_machoire += 1;
            } else {
                sans_machoire += 1;
            }
            if genome.regime > 0.0 {
                regimes += 1;
            }
            for cable in &genome.cables {
                if let RefNeurone::Entree { canal, .. } = cable.source {
                    canaux_vus.insert(canal);
                }
            }
        }
        assert!(avec_machoire > 0 && sans_machoire > 0);
        assert!(regimes > 0, "le régime n'a jamais muté");
        assert_eq!(canaux_vus.len(), 3, "canaux vus : {canaux_vus:?}");
    }

    #[test]
    fn ajouter_puis_retirer_la_machoire_garde_le_genome_valide() {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution {
            // Seules les mutations de la mâchoire.
            proba_perturber_corps: 0.0,
            proba_perturber_poids: 0.0,
            proba_remplacer_poids: 0.0,
            proba_perturber_biais: 0.0,
            proba_ajouter_yeux: 0.0,
            proba_retirer_yeux: 0.0,
            proba_ajouter_cable: 0.0,
            proba_desactiver_cable: 0.0,
            proba_inserer_neurone: 0.0,
            ..Default::default()
        };
        let mut p = ConfigPredation {
            actif: true,
            proba_ajouter_machoire: 1.0,
            proba_retirer_machoire: 0.0,
            ..Default::default()
        };
        let mut g = rng::creer(5);
        let mut genome = Genome::braitenberg(&c);
        muter(&mut genome, &e, &p, &mut g);
        let taille = genome.machoire.expect("mâchoire ajoutée").taille;
        assert!((TAILLE_MACHOIRE_MIN..=TAILLE_MACHOIRE_MAX).contains(&taille));
        genome.valider().unwrap();
        // Les mêmes probabilités, mâchoire présente : on ne l'ajoute pas
        // une seconde fois ; puis on la retire.
        p.proba_retirer_machoire = 1.0;
        p.proba_perturber_machoire = 0.0;
        p.proba_perturber_regime = 0.0;
        muter(&mut genome, &e, &p, &mut g);
        assert_eq!(genome.machoire, None);
        genome.valider().unwrap();
        // Le reste du génome n'a pas bougé.
        let mut attendu = Genome::braitenberg(&c);
        attendu.regime = genome.regime;
        assert_eq!(genome, attendu);
    }

    #[test]
    fn sans_predation_la_machoire_et_le_regime_ne_mutent_jamais() {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution::default();
        let p = ConfigPredation {
            actif: false,
            proba_ajouter_machoire: 1.0,
            proba_perturber_regime: 1.0,
            ..Default::default()
        };
        let mut g = rng::creer(9);
        let mut genome = Genome::depart(&c, &mut g);
        for _ in 0..200 {
            muter(&mut genome, &e, &p, &mut g);
        }
        assert_eq!((genome.machoire, genome.regime), (None, 0.0));
    }

    #[test]
    fn la_mutation_est_deterministe() {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution::default();
        let muter_n_fois = |graine| {
            let mut g = rng::deriver(graine, 7);
            let mut genome = Genome::braitenberg(&c);
            for _ in 0..200 {
                muter(
                    &mut genome,
                    &e,
                    &crate::config::ConfigPredation::default(),
                    &mut g,
                );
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
                muter(
                    &mut genome,
                    &e,
                    &crate::config::ConfigPredation::default(),
                    &mut g,
                );
            }
            let avant = genome.cerveau(1).unwrap();
            if !inserer_neurone(&mut genome, &mut g) {
                continue; // plus aucun câble actif : rien à couper
            }
            genome.valider().unwrap();
            let apres = genome.cerveau(1).unwrap();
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
        genome
            .cerveau(1)
            .unwrap()
            .evaluer(&[0.5, 0.0], &mut sorties);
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
        assert_eq!(genome.nombre_entrees(1), 4);

        retirer_paire_yeux(&mut genome, 1);
        genome.valider().unwrap();
        assert_eq!(genome.nombre_entrees(1), 2);
        assert_eq!(
            genome.cables.len(),
            1,
            "les câbles de la paire 1 sont partis"
        );
        // Le câble restant part maintenant de l'entrée 0 (œil gauche de la
        // seule paire) ; le cerveau reste évaluable.
        let cerveau = genome.cerveau(1).unwrap();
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
            ajouter_cable(&mut genome, 1.0, 1, &mut g);
            appels += 1;
            assert!(appels < 20, "les 4 paires libres devraient être trouvées");
        }
        genome.valider().unwrap();
        assert!(genome.cables.iter().all(|c| c.poids.abs() <= 1.0));
        assert!(
            !ajouter_cable(&mut genome, 1.0, 1, &mut g),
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
            muter(
                &mut genome,
                &e,
                &crate::config::ConfigPredation::default(),
                &mut g,
            );
            genome.valider().unwrap();
            if genome.rayon == RAYON_MIN || genome.rayon == RAYON_MAX {
                extremes.insert(genome.rayon.to_bits());
            }
        }
        assert_eq!(extremes.len(), 2, "rayon ramené aux deux bornes");
    }

    #[test]
    fn ajouter_cable_ctrnn_borne_la_part_recurrente_et_adoucit_les_poids() {
        let c = ConfigCreatures::default();
        let mut g = rng::creer(42);
        // 15 neurones cachés : sans contrôle, le tirage uniforme produirait
        // > 50 % de câbles cache → cache.
        let mut base = Genome::depart(&c, &mut g);
        for _ in 0..15 {
            let id = base.nouvel_identifiant();
            base.neurones_caches.push(NeuroneCache {
                id,
                biais: 0.0,
                tau: 0.05,
            });
        }
        // 1) proba_cable_recurrent = 0.0 -> jamais aucun câble cache -> cache.
        let mut sans_rec = base.clone();
        for _ in 0..40 {
            ajouter_cable_ctrnn(&mut sans_rec, 1.0, 0.25, 0.0, 3, 3, &mut g);
        }
        assert!(
            sans_rec
                .cables
                .iter()
                .all(|cb| !(matches!(cb.source, RefNeurone::Cache { .. })
                    && matches!(cb.cible, RefNeurone::Cache { .. }))),
            "aucun câble récurrent ne doit être ajouté quand proba_cable_recurrent = 0"
        );

        // 2) proba_cable_recurrent = 1.0 -> 100 % cache -> cache avec poids doux.
        let mut tout_rec = base.clone();
        for _ in 0..40 {
            ajouter_cable_ctrnn(&mut tout_rec, 1.0, 0.25, 1.0, 3, 3, &mut g);
        }
        assert_eq!(tout_rec.cables.len(), 40);
        assert!(tout_rec.cables.iter().all(|cb| {
            matches!(cb.source, RefNeurone::Cache { .. })
                && matches!(cb.cible, RefNeurone::Cache { .. })
                && cb.poids.abs() <= 0.25
        }));

        // 3) proba_cable_recurrent = 0.20 -> proportion proche de 20 % (loin du biais K²).
        let mut nb_rec = 0usize;
        let mut nb_tot = 0usize;
        for essai in 0..200 {
            let mut essai_genome = base.clone();
            let mut rng_essai = rng::creer(1000 + essai);
            if ajouter_cable_ctrnn(&mut essai_genome, 1.0, 0.25, 0.20, 3, 3, &mut rng_essai) {
                nb_tot += 1;
                let cb = essai_genome.cables.last().unwrap();
                if matches!(cb.source, RefNeurone::Cache { .. })
                    && matches!(cb.cible, RefNeurone::Cache { .. })
                {
                    nb_rec += 1;
                    assert!(cb.poids.abs() <= 0.25);
                }
            }
        }
        let ratio = nb_rec as f32 / nb_tot as f32;
        assert!(
            (0.10..=0.32).contains(&ratio),
            "ratio récurrent attendu proche de 0,20, obtenu {ratio:.3} ({nb_rec}/{nb_tot})"
        );
    }

    #[test]
    fn inserer_neurone_ctrnn_demarre_rapide_puis_evolue_vers_des_tau_longs() {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution {
            proba_perturber_corps: 0.0,
            proba_perturber_poids: 0.0,
            proba_remplacer_poids: 0.0,
            proba_perturber_biais: 0.0,
            proba_ajouter_yeux: 0.0,
            proba_retirer_yeux: 0.0,
            proba_ajouter_cable: 0.0,
            proba_desactiver_cable: 0.0,
            proba_inserer_neurone: 1.0,
            ..ConfigEvolution::default()
        };
        let p = ConfigPredation::default();
        let v = ConfigVieInterieure {
            actif: true,
            memoire_recurrente: true,
            tau_min: 0.05,
            tau_max: 120.0,
            proba_perturber_tau: 0.0,
            ..ConfigVieInterieure::default()
        };
        let mut g = rng::creer(7);
        let mut genome = Genome::braitenberg(&c);
        muter_avec_internes(&mut genome, &e, &p, &v, &mut g);
        assert_eq!(genome.neurones_caches.len(), 1);
        assert_eq!(
            genome.neurones_caches[0].tau, v.tau_min,
            "le nouveau neurone démarre rapide (tau_min) pour préserver le réflexe"
        );

        // Ensuite `perturber_taus` explore progressivement vers des τ plus longs.
        let mut v_mut = v;
        v_mut.proba_perturber_tau = 1.0;
        let e_tau = ConfigEvolution {
            proba_inserer_neurone: 0.0,
            ..e
        };
        let mut max_tau_vu = 0.0_f32;
        for _ in 0..80 {
            muter_avec_internes(&mut genome, &e_tau, &p, &v_mut, &mut g);
            let t = genome.neurones_caches[0].tau;
            assert!((v_mut.tau_min..=v_mut.tau_max).contains(&t));
            max_tau_vu = max_tau_vu.max(t);
        }
        assert!(
            max_tau_vu > 1.0,
            "la marche log-normale doit pouvoir atteindre des τ > 1 s (max vu : {max_tau_vu})"
        );
    }

    #[test]
    fn symetriser_circuit_cree_jumeau_miroir_directionnel_et_valide() {
        use crate::genome::Cote;

        let c = ConfigCreatures::default();
        let mut genome = Genome::immobile(&c);
        // Module asymétrique : EcouteA (+1,0) et CapSignal (+1,5) -> caché h -> Sortie::Gauche (+2,0).
        let hid = genome.nouvel_identifiant();
        genome.neurones_caches.push(NeuroneCache {
            id: hid,
            biais: -0.5,
            tau: 0.4,
        });
        let h = RefNeurone::Cache { id: hid };
        genome.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteA,
            },
            cible: h,
            poids: 1.0,
            actif: true,
        });
        genome.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::CapSignal,
            },
            cible: h,
            poids: 1.5,
            actif: true,
        });
        genome.cables.push(CableGene {
            source: h,
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.0,
            actif: true,
        });

        let mut g = rng::creer(14);
        assert!(symetriser_circuit(&mut genome, true, &mut g));
        genome
            .valider()
            .expect("le génome symétrisé doit rester valide");
        assert_eq!(genome.neurones_caches.len(), 2);
        let h_m = RefNeurone::Cache {
            id: genome.neurones_caches[1].id,
        };
        assert_eq!(genome.neurones_caches[1].biais, -0.5);
        assert_eq!(genome.neurones_caches[1].tau, 0.4);
        // CapSignal inversé en signe (-1.5) et sortie miroir vers Droite (+2.0).
        assert!(genome.cables.iter().any(|cb| cb.actif
            && cb.source
                == RefNeurone::Interne {
                    etat: EtatInterne::EcouteA
                }
            && cb.cible == h_m
            && (cb.poids - 1.0).abs() < 1e-6));
        assert!(genome.cables.iter().any(|cb| cb.actif
            && cb.source
                == RefNeurone::Interne {
                    etat: EtatInterne::CapSignal
                }
            && cb.cible == h_m
            && (cb.poids + 1.5).abs() < 1e-6));
        assert!(genome.cables.iter().any(|cb| cb.actif
            && cb.source == h_m
            && cb.cible == RefNeurone::Sortie { cote: Cote::Droite }
            && (cb.poids - 2.0).abs() < 1e-6));
    }

    #[test]
    fn dupliquer_module_copie_et_diverge_sans_cycle() {
        use crate::genome::Cote;

        let c = ConfigCreatures::default();
        let mut genome = Genome::immobile(&c);
        let hid = genome.nouvel_identifiant();
        genome.neurones_caches.push(NeuroneCache {
            id: hid,
            biais: 0.2,
            tau: 0.5,
        });
        let h = RefNeurone::Cache { id: hid };
        genome.cables.push(CableGene {
            source: RefNeurone::Entree {
                paire: genome.paires_yeux[0].id,
                cote: Cote::Gauche,
                canal: 0,
            },
            cible: h,
            poids: 1.0,
            actif: true,
        });
        genome.cables.push(CableGene {
            source: h,
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.0,
            actif: true,
        });

        let mut g = rng::creer(42);
        assert!(dupliquer_module(&mut genome, false, &mut g));
        genome
            .valider()
            .expect("le génome dupliqué doit rester acyclique et valide");
        assert_eq!(genome.neurones_caches.len(), 2);
        assert_eq!(genome.cables.len(), 4);
        assert!(
            (genome.cables[2].poids - 1.0).abs() > 1e-6
                || (genome.cables[3].poids - 1.0).abs() > 1e-6,
            "les poids du module dupliqué doivent diverger légèrement"
        );
    }

    #[test]
    fn mutations_modulaires_inactives_ne_consomment_aucun_tirage() {
        let c = ConfigCreatures::default();
        let e = ConfigEvolution::default();
        let p = ConfigPredation::default();
        let v = ConfigVieInterieure::default();
        assert_eq!(e.proba_symetriser_circuit, 0.0);
        assert_eq!(e.proba_dupliquer_module, 0.0);

        let mut g1 = rng::creer(99);
        let mut g2 = rng::creer(99);
        let mut gen1 = Genome::braitenberg(&c);
        let mut gen2 = Genome::braitenberg(&c);
        muter_avec_internes(&mut gen1, &e, &p, &v, &mut g1);
        muter_avec_internes(&mut gen2, &e, &p, &v, &mut g2);
        assert_eq!(gen1, gen2);
        assert_eq!(g1.get_word_pos(), g2.get_word_pos());
    }

    #[test]
    fn symetriser_circuit_cree_miroir_direct_oreille_stereo() {
        use crate::genome::Cote;

        let c = ConfigCreatures::default();
        let mut genome = Genome::immobile(&c);
        // Câble direct asymétrique : EcouteAGauche -> Sortie::Gauche (évitement côté gauche).
        genome.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteAGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.8,
            actif: true,
        });
        let mut g = rng::creer(14);
        assert!(symetriser_circuit(&mut genome, true, &mut g));
        genome.valider().expect("génome stéréo symétrisé valide");
        assert!(genome.cables.iter().any(|cb| cb.actif
            && cb.source
                == RefNeurone::Interne {
                    etat: EtatInterne::EcouteADroite
                }
            && cb.cible == RefNeurone::Sortie { cote: Cote::Droite }
            && (cb.poids - 1.8).abs() < 1e-6));
    }

    #[test]
    fn muter_cognition_meta_plasticite_borne_poids_et_maintient_genome_valide() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        genome.neurones_caches.push(NeuroneCache {
            id: 10,
            biais: 0.0,
            tau: 2.0,
        });
        genome.neurones_caches.push(NeuroneCache {
            id: 11,
            biais: 0.0,
            tau: 5.0,
        });
        genome.prochain_id = 12;
        // Injecter un poids explosif hérité (+24) pour vérifier le bornage anti-saturation.
        genome.cables[0].poids = 24.5;

        let cog = crate::cognition::ConfigCognition {
            actif: true,
            meta_plasticite_active: true,
            poids_meta_max: 6.0,
            proba_muter_plasticite_cable: 0.5,
            proba_basculer_modulateur: 0.3,
            ..crate::cognition::ConfigCognition::default()
        };
        let mut g = rng::creer(1801);
        for _ in 0..80 {
            muter_cognition(&mut genome, &cog, &mut g);
            genome.valider().expect("génome V2.1 toujours valide");
            assert!(
                genome.cables.iter().all(|cb| cb.poids.abs() <= 6.0 + 1e-6),
                "tous les poids doivent rester bornés par poids_meta_max"
            );
            assert!(genome.modulateurs_internes.len() <= MODULATEURS_INTERNES_MAX);
        }
        assert!(
            !genome.regles_plasticite.is_empty(),
            "des règles de plasticité locale doivent émerger par mutation"
        );
    }

    #[test]
    fn muter_cognition_meta_inactif_ne_consomme_aucun_tirage_supplementaire() {
        let c = ConfigCreatures::default();
        let mut g1 = Genome::braitenberg(&c);
        let mut g2 = Genome::braitenberg(&c);
        let cog = crate::cognition::ConfigCognition {
            actif: true,
            meta_plasticite_active: false,
            ..crate::cognition::ConfigCognition::default()
        };
        let mut r1 = rng::creer(42);
        let mut r2 = rng::creer(42);
        muter_cognition(&mut g1, &cog, &mut r1);
        // Même appel une deuxième fois pour vérifier que zéro tirage V2.1 n'est ajouté.
        muter_cognition(&mut g2, &cog, &mut r2);
        assert_eq!(g1, g2);
        assert_eq!(r1.get_word_pos(), r2.get_word_pos());
        assert!(g1.regles_plasticite.is_empty());
        assert!(g1.modulateurs_internes.is_empty());
    }

    #[test]
    fn purger_cables_et_regles_morts_supprime_inactifs_et_orphelins() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        // Désactive le second câble de Braitenberg et ajoute un câble orphelin.
        let cb_actif = (genome.cables[0].source, genome.cables[0].cible);
        let cb_inactif = (genome.cables[1].source, genome.cables[1].cible);
        genome.cables[1].actif = false;

        let pl_active = PlasticiteLocale {
            eta: 0.25,
            a: 0.5,
            b: 0.0,
            c: 0.0,
            d: 0.0,
            tau_eligibilite: 2.0,
        };
        let pl_figee = PlasticiteLocale {
            eta: 0.0,
            ..pl_active
        };
        genome.regles_plasticite.push(ReglePlasticiteCable {
            source: cb_actif.0,
            cible: cb_actif.1,
            plasticite: pl_active,
        });
        genome.regles_plasticite.push(ReglePlasticiteCable {
            source: cb_inactif.0,
            cible: cb_inactif.1,
            plasticite: pl_active,
        });
        genome.regles_plasticite.push(ReglePlasticiteCable {
            source: RefNeurone::Interne {
                etat: EtatInterne::Faim,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            plasticite: pl_active,
        });
        genome.regles_plasticite.push(ReglePlasticiteCable {
            source: cb_actif.0,
            cible: cb_actif.1,
            plasticite: pl_figee,
        });
        // Doublon actif sur la même arête : seule la dernière règle active doit rester.
        let pl_active_v2 = PlasticiteLocale {
            eta: 0.40,
            ..pl_active
        };
        genome.regles_plasticite.push(ReglePlasticiteCable {
            source: cb_actif.0,
            cible: cb_actif.1,
            plasticite: pl_active_v2,
        });

        purger_cables_et_regles_morts(&mut genome);
        assert_eq!(genome.cables.len(), 1);
        assert!(genome.cables[0].actif);
        assert_eq!(genome.regles_plasticite.len(), 1);
        assert_eq!(
            (
                genome.regles_plasticite[0].source,
                genome.regles_plasticite[0].cible
            ),
            cb_actif
        );
        assert!((genome.regles_plasticite[0].plasticite.eta - 0.40).abs() < 1e-6);
        genome.valider().expect("génome purgé valide");
    }

    #[test]
    fn muter_meta_plasticite_et_modularite_purgent_regles_sur_cables_inactifs() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        let cb_actif = (genome.cables[0].source, genome.cables[0].cible);
        let cb_inactif = (genome.cables[1].source, genome.cables[1].cible);
        genome.cables[1].actif = false;
        // Ajoute un câble actif quasi-nul destiné à être élagué par modularite_protegee.
        let cb_faible = CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::Faim,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 0.01,
            actif: true,
        };
        genome.cables.push(cb_faible);

        let pl = PlasticiteLocale {
            eta: 0.3,
            a: 0.6,
            b: 0.0,
            c: 0.0,
            d: 0.0,
            tau_eligibilite: 3.0,
        };
        genome.regles_plasticite = vec![
            ReglePlasticiteCable {
                source: cb_actif.0,
                cible: cb_actif.1,
                plasticite: pl,
            },
            ReglePlasticiteCable {
                source: cb_inactif.0,
                cible: cb_inactif.1,
                plasticite: pl,
            },
            ReglePlasticiteCable {
                source: cb_faible.source,
                cible: cb_faible.cible,
                plasticite: pl,
            },
            ReglePlasticiteCable {
                source: RefNeurone::Interne {
                    etat: EtatInterne::Peur,
                },
                cible: RefNeurone::Sortie { cote: Cote::Droite },
                plasticite: pl,
            },
        ];

        let cog = crate::cognition::ConfigCognition {
            actif: true,
            meta_plasticite_active: true,
            modularite_protegee: true,
            proba_muter_plasticite_cable: 0.0,
            proba_basculer_modulateur: 0.0,
            proba_muter_taux_module: 0.0,
            seuil_elagage_bloat: 1,
            ..crate::cognition::ConfigCognition::default()
        };
        let mut rng = rng::creer(196);
        muter_cognition(&mut genome, &cog, &mut rng);

        // Le câble inactif ET le câble faible élagué doivent être purgés,
        // ainsi que leurs règles de plasticité et la règle absente.
        assert_eq!(genome.cables.len(), 1);
        assert!(genome.cables[0].actif);
        assert_eq!(genome.regles_plasticite.len(), 1);
        assert_eq!(
            (
                genome.regles_plasticite[0].source,
                genome.regles_plasticite[0].cible
            ),
            cb_actif
        );
        genome
            .valider()
            .expect("génome purgé après cognition valide");
    }

    #[test]
    fn elagage_bloat_modularite_purge_aussi_neurone_cache_devenu_orphelin() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        let id_h = genome.nouvel_identifiant();
        genome.neurones_caches.push(NeuroneCache {
            id: id_h,
            biais: 0.0,
            tau: 1.0,
        });
        genome.modulateurs_internes.push(id_h);
        genome.modules_caches.push((id_h, 1));
        genome.taux_mutation_modules.push(1.0);
        // Seul câble connecté à `id_h`, avec poids quasi-nul voué à l'élagage anti-bloat.
        genome.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::Faim,
            },
            cible: RefNeurone::Cache { id: id_h },
            poids: 0.005,
            actif: true,
        });
        let cog = crate::cognition::ConfigCognition {
            actif: true,
            meta_plasticite_active: false,
            modularite_protegee: true,
            proba_muter_taux_module: 0.0,
            seuil_elagage_bloat: 2,
            ..crate::cognition::ConfigCognition::default()
        };
        let mut rng = rng::creer(197);
        muter_cognition(&mut genome, &cog, &mut rng);

        assert!(genome.neurones_caches.is_empty());
        assert!(genome.modulateurs_internes.is_empty());
        assert!(genome.modules_caches.is_empty());
        assert_eq!(genome.cables.len(), 2);
        genome.valider().expect("génome élagué valide");
    }

    #[test]
    fn proba_figer_synapse_plastique_evite_saturation_v21() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        // Ajoute 18 câbles supplémentaires pour disposer d'un échantillon significatif (20 câbles).
        for k in 0..18u32 {
            let id_h = genome.nouvel_identifiant();
            genome.neurones_caches.push(NeuroneCache {
                id: id_h,
                biais: 0.0,
                tau: 1.0,
            });
            genome.cables.push(CableGene {
                source: RefNeurone::Cache { id: id_h },
                cible: RefNeurone::Sortie {
                    cote: if k % 2 == 0 {
                        Cote::Gauche
                    } else {
                        Cote::Droite
                    },
                },
                poids: 0.5,
                actif: true,
            });
        }
        let cog = crate::cognition::ConfigCognition {
            actif: true,
            meta_plasticite_active: true,
            proba_muter_plasticite_cable: 0.12,
            proba_figer_synapse_plastique: 0.25,
            proba_basculer_modulateur: 0.0,
            ..crate::cognition::ConfigCognition::default()
        };
        let mut rng = rng::creer(1972);
        for _ in 0..250 {
            muter_cognition(&mut genome, &cog, &mut rng);
        }
        let actives = genome.nombre_cables_actifs();
        let plastiques = genome.regles_plasticite.len();
        assert!(
            plastiques > 0 && plastiques < actives,
            "les synapses innées et plastiques doivent coexister ({plastiques}/{actives})"
        );
    }
}
