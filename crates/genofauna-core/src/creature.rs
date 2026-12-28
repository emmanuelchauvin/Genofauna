//! Créature : un corps (plan d'organes + corps physique) et un cerveau,
//! construits depuis son **génome** ; un pilote (cerveau ou hasard) ; de
//! l'énergie.

use crate::bilan::BilanEnergie;
use crate::cerveau::Cerveau;
use crate::config::{ConfigCreatures, ConfigPredation, ConfigVieInterieure, TypeCerveau};
use crate::culture::ConfigCulture;
use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::flore::MemoireDelta;
use crate::genome::{ErreurGenome, Genome};
use crate::geometrie::Vec2;
use crate::memoire_rapide::{
    ConfigMemoireRapide, DIM_CLE_MEMOIRE, DIM_VAL_MEMOIRE, MemoireRapide, signature_individuelle,
};
use crate::memoire_sociale::{ConfigMemoireSociale, MemoireSociale};
use crate::niche::ConfigNiche;
use crate::objets_physiques::ConfigObjetsPhysiques;
use crate::organes::{PlanCorps, TypeOrgane};
use crate::outils::ConfigOutils;
use crate::perception::OeilPrecalcule;
use crate::physique::CorpsPhysique;
use crate::rng::Generateur;
use crate::social::ConfigSocial;

/// Ce qui décide des commandes des déplaceurs.
#[derive(Debug, Clone, PartialEq)]
pub enum Pilote {
    /// Le réseau de neurones décrit par le génome.
    Cerveau(Cerveau),
    /// Une commande aléatoire dans `[0, 1]` par déplaceur, tirée à chaque
    /// pas avec le générateur de la créature (témoin).
    Hasard,
}

/// D'où vient une créature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigineCreature {
    /// Née au démarrage du monde.
    Depart,
    /// Née d'un parent (évolution).
    Reproduction,
    /// Née pour ramener la population au plancher (évolution).
    Reensemencement,
}

/// Une créature vivante.
#[derive(Debug, Clone)]
pub struct Creature {
    pub id: Identifiant,
    /// Le génome dont la créature est faite.
    pub genome: Genome,
    pub origine: OrigineCreature,
    /// Parent (`None` pour une créature née au démarrage ou par
    /// réensemencement).
    pub parent: Option<Identifiant>,
    /// 0 pour un fondateur, celle du parent + 1 sinon.
    pub generation: u32,
    /// Fondateur de la lignée : l'ancêtre né au démarrage ou par
    /// réensemencement (la créature elle-même si elle en est un).
    pub fondateur: Identifiant,
    /// Nombre de descendants directs (petits).
    pub descendants: u32,
    pub corps: CorpsPhysique,
    pub plan: PlanCorps,
    pub pilote: Pilote,
    /// Énergie de réserve : se dépense, se gagne en mangeant. À zéro, la
    /// créature meurt.
    pub energie: Energie,
    /// Énergie immobilisée dans le corps, rendue sous forme de carcasse à
    /// la mort.
    pub energie_corps: Energie,
    /// Métabolisme, par seconde (selon la taille du corps).
    pub cout_corps: f32,
    /// Coût de tous les yeux, par seconde (selon leur portée et leur
    /// ouverture).
    pub cout_yeux: f32,
    /// Métabolisme de la mâchoire, par seconde : 0 sans mâchoire ou sans
    /// prédation.
    pub cout_machoire: f32,
    /// Prix du cerveau, par seconde (neurones cachés et câbles actifs) :
    /// 0 si l'évolution est inactive, ce que fixe le monde.
    pub cout_cerveau: f32,
    /// Âge, en pas.
    pub age: u64,
    pub granules_mangees: u64,
    pub energie_mangee: Energie,
    /// Créatures tuées par cette créature (prédation).
    pub proies_tuees: u32,
    /// Créature qui l'a tuée, si elle meurt tuée (prédation) ; `None` pour
    /// une mort de faim.
    pub tuee_par: Option<Identifiant>,
    /// Sous-générateur propre : `rng::deriver(graine, id)`.
    pub generateur: Generateur,
    /// Dernières entrées du cerveau (œil × canal).
    pub entrees: Vec<f32>,
    /// Dernières commandes des déplaceurs, dans `[0, 1]`.
    pub commandes: Vec<f32>,
    /// Morte pendant le pas en cours : retirée lors du compactage.
    pub morte: bool,
    /// Bilan d'énergie depuis la naissance (étape 5c, diagnostic) : mesure
    /// seulement, hors de l'empreinte, lu par aucune règle.
    pub bilan: BilanEnergie,
    /// Juvénile (étape 5c, croissance) : née d'une reproduction plus petite
    /// que l'adulte, elle grandit encore. Elle ne se reproduit pas. Faux
    /// pour une créature adulte, et toujours faux sans croissance.
    pub en_croissance: bool,
    /// Délai restant (en pas) avant que la créature puisse migrer de nouveau
    /// entre îlots (étape 6, anti ping-pong). Toujours 0 hors archipel.
    pub cooldown_migration: u32,
    /// Code numérique de l'îlot d'origine de la lignée (étape 6 ; 0 hors
    /// archipel). Propagé aux descendants pour suivre la colonisation.
    pub ilot_origine: u16,
    /// États internes dans `[0 ; 1]` (étape 7a : vie intérieure ; toujours 0
    /// tant que `[vie_interieure]` est inactif).
    pub faim: f32,
    pub peur: f32,
    pub fatigue: f32,
    /// États persistants `h_i(t)` des neurones cachés en mode CTRNN récurrent
    /// (étape 7b, dans `[−1 ; 1]` ; vide hors mode CTRNN).
    pub etats_caches: Vec<f32>,
    /// Facteurs `α_i = 1 − exp(−dt / τ_i)` précalculés à la naissance pour le
    /// CTRNN (vide hors mode CTRNN).
    pub(crate) alphas_caches: Vec<f32>,
    /// Paramètres trigonométriques précalculés des yeux (hors empreinte,
    /// dérivés du plan du corps à la naissance).
    pub(crate) yeux_precalcules: Vec<OeilPrecalcule>,
    /// Micro-matrice associative DeltaNet `4 × 4` (étape 8b.3a : apprentissage
    /// *one-shot* des fruits riches et baies toxiques ; nulle hors `[flore]`).
    pub memoire_delta: MemoireDelta,
    /// Intensité du cri / signal bioluminescent émis au pas courant dans `[0 ; 1]`
    /// (étape 8b.3b ; toujours `0.0` tant que `[social]` est inactif).
    pub cri: f32,
    /// Hauteur de vol 3D au-dessus du sol ou du niveau de l'eau (étape 9a ;
    /// `0.0` au sol ou tant que `[vol]` est inactif).
    pub hauteur_vol: f32,
    /// Identifiant d'espèce biologique émergente (étape 10a ; `0` tant que
    /// `[reproduction]` est inactif).
    pub espece_id: u32,
    /// Niveau courant d'empoisonnement dans `[0 ; 1]` (étape 10c ; toujours
    /// `0.0` tant que `[ecologie]` est inactif).
    pub empoisonnement: f32,
    /// Graine de fruit riche en transit intestinal `(espece, pas_restants)`
    /// pour la dispersion par la faune (endozoochorie, Niveau 2 flore ; `None`
    /// hors `flore.flore_evolutive`).
    pub graine_transportee: Option<(u8, u16)>,
    /// Signal neuromodulateur interne dans `[−1 ; +1]` (étape 11 : récompense
    /// énergétique > 0, douleur/toxine < 0 ; toujours `0.0` hors plasticité Hebb).
    pub neuromodulateur: f32,
    /// Énergie alimentaire transportée dans la poche/gueule (étape 12 :
    /// stockage/caches ; conservation exacte `Energie(i64)` ; toujours `ZERO`
    /// tant que `[niche]` est inactif).
    pub energie_transportee: Energie,
    /// Espèce de la granule transportée (pour la restituer fidèlement au dépôt).
    pub espece_transportee: u8,
    /// Dernière commande de la sortie cérébrale `Niche` dans `[0 ; 1]` (étape 12).
    pub action_niche: f32,
    /// Délai anti-oscillation (en pas) avant une nouvelle saisie/dépôt (étape 12).
    pub cooldown_niche: u16,
    /// Qualité d'abri du nid allié à la position courante dans `[0 ; 1]` (étape 12).
    pub abri_nid: f32,
    /// Intensités des canaux vocaux/visuels libres A et B dans `[0 ; 1]` (étape 13).
    pub signal_a: f32,
    pub signal_b: f32,
    /// Dernières intensités reçues d'alliés sur les canaux A et B dans `[0 ; 1]` (étape 13).
    pub ecoute_a: f32,
    pub ecoute_b: f32,
    /// Mémoire sociale associative individuelle (étape 17b — Palier 2).
    pub memoire_sociale: MemoireSociale,
    /// Dernière réputation perçue du voisin identifié le plus proche dans `[−1 ; +1]` (étape 17b-bis).
    pub reputation_proche: f32,
    /// Dernière familiarité perçue du voisin identifié le plus proche dans `[0 ; 1]` (étape 17b-bis).
    pub familiarite_proche: f32,
    /// Identifiant de la pierre outil actuellement portée (`None` si mains libres, étape 17c).
    pub objet_porte: Option<Identifiant>,
    /// Dernière commande de sortie `ActionOutil` dans `[0 ; 1]` (étape 17c).
    pub action_outil: f32,
    /// Compte à rebours anti-oscillation (en pas) pour saisie/lâcher d'objet outil (étape 17c).
    pub cooldown_outil: u16,
    /// Signature individuelle continue normalisée dans `[−1 ; +1]^3` (V2.2 — 18b),
    /// dérivée déterministiquement de `id` (surchargeable en test OOD).
    pub signature_individuelle: [f32; DIM_CLE_MEMOIRE],
    /// Mémoire associative interne rapide (*Fast Weights*, V2.2 — 18b). `None` tant
    /// que `[memoire_rapide]` est inactif (coût mémoire quasi nul en V1).
    pub memoire_rapide: Option<Box<MemoireRapide>>,
    /// Dernière signature individuelle perçue du voisin proche (V2.2 — 18b).
    pub derniere_signature_vue: [f32; DIM_CLE_MEMOIRE],
    /// Dernière sortie `MemoirePorte` dans `[0 ; 1]` (V2.2 — 18b).
    pub action_memoire_porte: f32,
    /// Dernières sorties centrées `MemoireValEcrire0/1` dans `[−1 ; +1]` (V2.2 — 18b).
    pub action_memoire_val: [f32; DIM_VAL_MEMOIRE],
    /// Identifiant de l'`ObjetPhysique` actuellement saisi (`None` si mains libres, V2.3 — 18c).
    pub objet_physique_porte: Option<Identifiant>,
    /// Dernières commandes `[Prehension, Impulsion, Liaison]` dans `[0 ; 1]` (V2.3 — 18c).
    pub action_prehension: f32,
    pub action_impulsion: f32,
    pub action_liaison: f32,
    /// Compte à rebours anti-oscillation (en pas) pour saisie/relâchement/liaison (V2.3 — 18c).
    pub cooldown_objet_phys: u16,
    /// Qualité d'abri thermique fournie par des objets physiques ancrés/liés `[0 ; 1]` (V2.3 — 18c).
    pub abri_objet_phys: f32,
    /// Intensités des 3 bandes vocales continues `[0 ; 1]^3` (V2.4 — 18d).
    pub bandes_vocales: [f32; crate::culture::NB_BANDES_VOCALES],
    /// Bonus métabolique temporaire conféré par un coopérateur proche en mode
    /// `memoire_rapide.ecologie_sociale_repetee` (Étape 19b, `0.0` par défaut).
    pub bonus_cooperateur_social: f32,
}

impl Creature {
    /// Crée une créature depuis son génome, avec `energie_initiale` en
    /// réserve. Avec `hasard`, les commandes sont tirées au hasard au lieu
    /// d'être calculées par le cerveau (témoin de l'étape 3). La créature
    /// est un fondateur né au démarrage, sans prix de cerveau : le monde
    /// complète ces champs au besoin.
    ///
    /// Refusé si le génome ne se traduit pas en cerveau valide dans ce
    /// monde (par exemple un câble qui part du canal « danger » dans un
    /// monde sans prédation).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        Self::depuis_genome_avec_internes(
            id,
            position,
            orientation,
            genome,
            hasard,
            config,
            predation,
            &ConfigVieInterieure::default(),
            generateur,
        )
    }

    /// Comme [`Creature::depuis_genome`], en tenant compte de `[vie_interieure]`
    /// (étape 7a : 3 entrées internes supplémentaires quand `vie_interieure.actif`).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome_avec_internes(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        Self::depuis_genome_complet(
            id,
            position,
            orientation,
            genome,
            hasard,
            config,
            predation,
            vie_interieure,
            &ConfigSocial::default(),
            generateur,
        )
    }

    /// Construction complète d'une créature, incluant `[social]` (étape 8b.3b :
    /// masse de carapace, 4e canal `Allie` et 3e sortie `Cri`).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome_complet(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        Self::depuis_genome_complet_niche(
            id,
            position,
            orientation,
            genome,
            hasard,
            config,
            predation,
            vie_interieure,
            social,
            &ConfigNiche::default(),
            generateur,
        )
    }

    /// Construction complète d'une créature, incluant `[social]` et `[niche]`
    /// (étape 12 : entrées `Transport`/`AbriNid`/`CapNid` et sortie `Niche`).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome_complet_niche(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        Self::depuis_genome_complet_culture(
            id,
            position,
            orientation,
            genome,
            hasard,
            config,
            predation,
            vie_interieure,
            social,
            niche,
            &ConfigCulture::default(),
            generateur,
        )
    }

    /// Construction complète d'une créature, incluant `[social]`, `[niche]` et
    /// `[culture]` (étape 13 : entrées `EcouteA`/`EcouteB`/`CapSignal` et
    /// sorties `SignalA`/`SignalB`).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome_complet_culture(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        Self::depuis_genome_complet_social_mem(
            id,
            position,
            orientation,
            genome,
            hasard,
            config,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            &ConfigMemoireSociale::default(),
            generateur,
        )
    }

    /// Construction complète d'une créature incluant `[memoire_sociale]` (étape 17b).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome_complet_social_mem(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        memoire_sociale: &ConfigMemoireSociale,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        Self::depuis_genome_complet_outils(
            id,
            position,
            orientation,
            genome,
            hasard,
            config,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            memoire_sociale,
            &ConfigOutils::default(),
            generateur,
        )
    }

    /// Construction complète d'une créature incluant `[outils]` (étape 17c).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome_complet_outils(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        memoire_sociale: &ConfigMemoireSociale,
        outils: &ConfigOutils,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        Self::depuis_genome_complet_memoire_rapide(
            id,
            position,
            orientation,
            genome,
            hasard,
            config,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            memoire_sociale,
            outils,
            &ConfigMemoireRapide::default(),
            generateur,
        )
    }

    /// Construction complète d'une créature incluant `[memoire_rapide]` (V2.2 — étape 18b).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome_complet_memoire_rapide(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        memoire_sociale: &ConfigMemoireSociale,
        outils: &ConfigOutils,
        memoire_rapide: &ConfigMemoireRapide,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        Self::depuis_genome_complet_v2(
            id,
            position,
            orientation,
            genome,
            hasard,
            config,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            memoire_sociale,
            outils,
            memoire_rapide,
            &ConfigObjetsPhysiques::default(),
            generateur,
        )
    }

    /// Construction complète V2 d'une créature incluant `[objets_physiques]` (V2.3 — étape 18c).
    #[allow(clippy::too_many_arguments)]
    pub fn depuis_genome_complet_v2(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        memoire_sociale: &ConfigMemoireSociale,
        outils: &ConfigOutils,
        memoire_rapide: &ConfigMemoireRapide,
        objets_physiques: &ConfigObjetsPhysiques,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        let mut phenotype = genome.phenotype_complet_v2(
            config,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            memoire_sociale,
            outils,
            memoire_rapide,
            objets_physiques,
        )?;
        let plan = phenotype.plan;
        if memoire_rapide.actif && memoire_rapide.encodage_valeur_centre {
            let idx_mr_out = plan.nombre(TypeOrgane::Deplaceur)
                + social.sorties_supplementaires()
                + niche.sorties_supplementaires()
                + culture.sorties_supplementaires()
                + outils.sorties_supplementaires();
            if idx_mr_out + 2 < phenotype.cerveau.biais.len() {
                phenotype.cerveau.biais[idx_mr_out + 1] += 0.5;
                phenotype.cerveau.biais[idx_mr_out + 2] += 0.5;
            }
        }
        let mut corps = CorpsPhysique::new(position, phenotype.masse, phenotype.rayon);
        corps.orientation = orientation;
        let nombre_canaux =
            predation.nombre_canaux() + usize::from(social.actif && predation.actif);
        let nb_entrees = plan.nombre(TypeOrgane::Oeil) * nombre_canaux
            + vie_interieure.nombre_entrees()
            + niche.entrees_supplementaires()
            + culture.entrees_supplementaires()
            + memoire_sociale.entrees_supplementaires()
            + outils.entrees_supplementaires()
            + memoire_rapide.entrees_supplementaires()
            + objets_physiques.entrees_supplementaires();
        let entrees = vec![0.0; nb_entrees];
        let commandes = vec![
            0.0;
            plan.nombre(TypeOrgane::Deplaceur)
                + social.sorties_supplementaires()
                + niche.sorties_supplementaires()
                + culture.sorties_supplementaires()
                + outils.sorties_supplementaires()
                + memoire_rapide.sorties_supplementaires()
                + objets_physiques.sorties_supplementaires()
        ];
        let yeux_precalcules = plan
            .organes_de_type(TypeOrgane::Oeil)
            .map(|o| OeilPrecalcule::nouveau(o.position, o.orientation, o.portee, o.demi_angle))
            .collect();
        let pilote = if hasard {
            Pilote::Hasard
        } else {
            Pilote::Cerveau(phenotype.cerveau)
        };
        let faim = if vie_interieure.actif && config.energie_max > 0.0 {
            (1.0 - config.energie_initiale / config.energie_max).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let nb_caches = if vie_interieure.memoire_recurrente {
            match &pilote {
                Pilote::Cerveau(c) => c.nombre_caches,
                Pilote::Hasard => 0,
            }
        } else {
            0
        };
        let etats_caches = vec![0.0; nb_caches];
        let alphas_caches = vec![1.0; nb_caches];
        Ok(Self {
            id,
            genome,
            origine: OrigineCreature::Depart,
            parent: None,
            generation: 0,
            fondateur: id,
            descendants: 0,
            corps,
            plan,
            pilote,
            energie: Energie::depuis_unites(config.energie_initiale),
            energie_corps: phenotype.energie_corps,
            cout_corps: phenotype.cout_corps,
            cout_yeux: phenotype.cout_yeux,
            cout_machoire: phenotype.cout_machoire,
            cout_cerveau: 0.0,
            age: 0,
            granules_mangees: 0,
            proies_tuees: 0,
            tuee_par: None,
            energie_mangee: Energie::ZERO,
            generateur,
            entrees,
            commandes,
            morte: false,
            // Le pas de naissance est fixé par le monde à l'inscription.
            bilan: BilanEnergie::naissance(0, Energie::depuis_unites(config.energie_initiale)),
            en_croissance: false,
            cooldown_migration: 0,
            ilot_origine: 0,
            faim,
            peur: 0.0,
            fatigue: 0.0,
            etats_caches,
            alphas_caches,
            yeux_precalcules,
            memoire_delta: MemoireDelta::nouvelle(),
            cri: 0.0,
            hauteur_vol: 0.0,
            espece_id: 0,
            empoisonnement: 0.0,
            graine_transportee: None,
            neuromodulateur: 0.0,
            energie_transportee: Energie::ZERO,
            espece_transportee: 0,
            action_niche: 0.0,
            cooldown_niche: 0,
            abri_nid: 0.0,
            signal_a: 0.0,
            signal_b: 0.0,
            ecoute_a: 0.0,
            ecoute_b: 0.0,
            memoire_sociale: MemoireSociale::nouvelle(),
            reputation_proche: 0.0,
            familiarite_proche: 0.0,
            objet_porte: None,
            action_outil: 0.0,
            cooldown_outil: 0,
            signature_individuelle: signature_individuelle(id),
            memoire_rapide: memoire_rapide
                .actif
                .then(|| Box::new(MemoireRapide::vide())),
            derniere_signature_vue: [0.0; DIM_CLE_MEMOIRE],
            action_memoire_porte: 0.0,
            action_memoire_val: [0.0; DIM_VAL_MEMOIRE],
            objet_physique_porte: None,
            action_prehension: 0.0,
            action_impulsion: 0.0,
            action_liaison: 0.0,
            cooldown_objet_phys: 0,
            abri_objet_phys: 0.0,
            bandes_vocales: [0.0; crate::culture::NB_BANDES_VOCALES],
            bonus_cooperateur_social: 0.0,
        })
    }

    /// Précalcule les facteurs `α_i = 1 − exp(−dt / τ_i)` des neurones cachés
    /// CTRNN une fois pour toute la vie de la créature.
    pub fn initialiser_ctrnn(&mut self, dt: f32) {
        let Pilote::Cerveau(cerveau) = &self.pilote else {
            return;
        };
        if !cerveau.est_recurrent() {
            return;
        }
        self.etats_caches.resize(cerveau.nombre_caches, 0.0);
        self.alphas_caches.clear();
        self.alphas_caches
            .extend(self.genome.neurones_caches.iter().map(|n| {
                if n.tau <= 0.0 {
                    1.0
                } else {
                    (1.0 - (-dt / n.tau).exp()).clamp(0.0, 1.0)
                }
            }));
    }

    /// Donne au corps la taille `facteur × rayon adulte` (étape 5c,
    /// croissance) : rayon du corps physique, et organes replacés au bord
    /// de ce corps. La masse, les coûts et l'énergie du corps restent ceux
    /// de l'adulte. À `facteur = 1`, le corps est exactement celui de
    /// l'adulte.
    pub fn prendre_taille(&mut self, facteur: f32) {
        let rayon = if facteur >= 1.0 {
            self.genome.rayon
        } else {
            self.genome.rayon * facteur
        };
        self.corps.rayon = rayon;
        self.plan = self.genome.plan_au_rayon(rayon);
        for (pre, o) in self
            .yeux_precalcules
            .iter_mut()
            .zip(self.plan.organes_de_type(TypeOrgane::Oeil))
        {
            pre.position = o.position;
        }
    }

    /// Crée une créature de l'étape 3, au corps fixe, selon le type de
    /// cerveau (`braitenberg`, `hasard` ou `immobile`), dans un monde sans
    /// prédation.
    pub fn depuis_type(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        config: &ConfigCreatures,
        type_cerveau: TypeCerveau,
        generateur: Generateur,
    ) -> Self {
        Self::depuis_genome(
            id,
            position,
            orientation,
            Genome::pour_type(type_cerveau, config),
            type_cerveau == TypeCerveau::Hasard,
            config,
            &ConfigPredation::default(),
            generateur,
        )
        .expect("les génomes de l'étape 3 sont valides")
    }

    /// Énergie totale portée par la créature : réserve + corps + nourriture transportée.
    pub fn energie_totale(&self) -> Energie {
        self.energie + self.energie_corps + self.energie_transportee
    }

    /// Position d'un point du repère local, dans le repère du monde.
    pub fn vers_monde(&self, local: Vec2) -> Vec2 {
        self.corps.position + local.tourner(self.corps.orientation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng;

    #[test]
    fn une_creature_de_l_etape_3_garde_son_corps_et_ses_couts() {
        let c = ConfigCreatures::default();
        let creature = Creature::depuis_type(
            1,
            Vec2::new(10.0, 10.0),
            0.0,
            &c,
            TypeCerveau::Braitenberg,
            rng::deriver(1, 1),
        );
        assert_eq!(
            creature.plan,
            PlanCorps::fixe(c.rayon, c.angle_oeil, c.portee_oeil, c.demi_angle_oeil)
        );
        assert_eq!(creature.pilote, Pilote::Cerveau(Cerveau::braitenberg()));
        assert_eq!(creature.corps.masse, c.masse);
        assert_eq!(creature.corps.rayon, c.rayon);
        assert_eq!(creature.energie, Energie::depuis_unites(c.energie_initiale));
        assert_eq!(
            creature.energie_corps,
            Energie::depuis_unites(c.energie_corps)
        );
        assert_eq!(creature.cout_corps, c.cout_base);
        assert_eq!(creature.cout_yeux, c.cout_oeil * 2.0);
        assert_eq!(creature.entrees.len(), 2);
        assert_eq!(creature.commandes.len(), 2);
    }

    #[test]
    fn hasard_et_immobile_ont_le_meme_corps_sans_cable() {
        let c = ConfigCreatures::default();
        let creer = |type_cerveau| {
            Creature::depuis_type(1, Vec2::ZERO, 0.0, &c, type_cerveau, rng::deriver(1, 1))
        };
        let hasard = creer(TypeCerveau::Hasard);
        let immobile = creer(TypeCerveau::Immobile);
        assert_eq!(hasard.pilote, Pilote::Hasard);
        assert_eq!(immobile.pilote, Pilote::Cerveau(Cerveau::vide(2, 2)));
        assert_eq!(hasard.plan, immobile.plan);
        assert_eq!(hasard.genome, immobile.genome);
    }

    #[test]
    fn un_juvenile_a_les_organes_au_bord_de_son_corps_et_les_couts_de_l_adulte() {
        let c = ConfigCreatures::default();
        let adulte = Creature::depuis_type(
            1,
            Vec2::ZERO,
            0.0,
            &c,
            TypeCerveau::Braitenberg,
            rng::deriver(1, 1),
        );
        let mut petit = adulte.clone();
        petit.prendre_taille(0.5);
        assert_eq!(petit.corps.rayon, c.rayon * 0.5);
        let bouche = |cr: &Creature| {
            cr.plan
                .organes_de_type(TypeOrgane::Bouche)
                .next()
                .unwrap()
                .position
        };
        assert_eq!(bouche(&petit), Vec2::new(c.rayon * 0.5, 0.0));
        assert_eq!(petit.corps.masse, adulte.corps.masse);
        assert_eq!(petit.energie_corps, adulte.energie_corps);
        assert_eq!(petit.cout_corps, adulte.cout_corps);
        // Adulte de nouveau : exactement le corps de départ.
        petit.prendre_taille(1.0);
        assert_eq!(petit.corps, adulte.corps);
        assert_eq!(petit.plan, adulte.plan);
    }
}
