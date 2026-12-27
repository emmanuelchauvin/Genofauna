//! Paramètres du monde.
//!
//! La lecture du fichier TOML se fait dans l'atelier (`genofauna-lab`) ;
//! ici, on ne décrit que la structure, ses valeurs par défaut et sa validation.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::entites::{Identifiant, RAYON_BILLE};
use crate::obstacles::Fourre;

/// Tous les paramètres qui décrivent un monde.
///
/// Les valeurs par défaut (`ConfigMonde::default()`) sont identiques à celles
/// du fichier `config/monde-defaut.toml` ; un test de l'atelier le vérifie.
/// Un champ absent du fichier prend sa valeur par défaut ; un champ inconnu
/// est refusé (faute de frappe probable).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigMonde {
    /// Graine du générateur aléatoire : même graine, même simulation.
    pub graine: u64,
    /// Largeur du monde, en unités de monde (u).
    pub largeur: f32,
    /// Hauteur du monde, en unités de monde (u).
    pub hauteur: f32,
    /// Durée simulée d'un pas, en secondes (1/30 par défaut).
    pub pas_de_temps: f32,
    /// Budget d'énergie : quantité maximale d'énergie présente dans le monde.
    pub energie_totale_max: f32,
    /// Nombre de granules qui repoussent par seconde simulée.
    pub debit_nourriture: f32,
    /// Énergie contenue dans une granule.
    pub energie_par_granule: f32,
    /// Nombre de granules posées au démarrage (dans la limite du budget).
    pub granules_initiales: u32,
    /// Gradient nord-sud de la nourriture (étape 5c), dans [0 ; 1[ : la
    /// densité des granules qui naissent du réservoir vaut `1 + g` fois la
    /// moyenne au sud (`y = 0`) et `1 − g` au nord (`y = hauteur`), en ligne
    /// droite entre les deux. 0 = monde homogène, comme avant l'étape 5c.
    pub gradient_nord_sud: f32,
    /// Période de rotation de la zone fertile des granules, en secondes
    /// simulées (étape 7b, saisons rapides : ex. 120 s). 0 (défaut) : zone
    /// fertile fixe au sud selon `gradient_nord_sud`.
    pub periode_saison_nourriture: f32,
    /// Coût du froid au nord (étape 5c, choix Y — règle de Bergmann), par
    /// seconde pour un corps de rayon 1 au bord nord (`y = hauteur`) :
    /// `cout_froid_nord × (y / hauteur) / rayon_adulte²`. Les petits corps
    /// perdent plus de chaleur au nord que les gros ; au sud (`y = 0`), le
    /// coût est nul. 0 (défaut) : pas de coût du froid.
    pub cout_froid_nord: f32,
    /// Rayon d'une granule, en unités de monde.
    pub rayon_granule: f32,
    /// Amortissement de la vitesse, par seconde.
    pub frottement: f32,
    /// Amortissement de la rotation, par seconde.
    pub frottement_angulaire: f32,
    /// Rebond contre les murs : 0 = aucun, 1 = parfait.
    pub restitution_murs: f32,
    /// Taille d'une cellule de la grille spatiale, en unités de monde.
    pub taille_cellule_grille: f32,
    /// Nombre de billes d'essai (entités mobiles de test, sans cerveau).
    pub billes_essai: u32,
    /// Créatures (section `[creatures]` du fichier TOML).
    pub creatures: ConfigCreatures,
    /// Évolution (section `[evolution]`, étape 5a).
    pub evolution: ConfigEvolution,
    /// Prédation (section `[predation]`, étape 5b).
    pub predation: ConfigPredation,
    /// Croissance des petits (section `[croissance]`, étape 5c, choix C) :
    /// sans effet par défaut, chaque créature naît à sa taille adulte.
    pub croissance: ConfigCroissance,
    /// Vieillissement des créatures (section `[vieillissement]`, étape 5c) :
    /// sans effet par défaut (`debut = 0`).
    pub vieillissement: ConfigVieillissement,
    /// Vie intérieure (section `[vie_interieure]`, étape 7a) : faim, peur,
    /// fatigue ajoutées comme entrées du cerveau + essoufflement musculaire.
    /// Inactif par défaut (`actif = false`, empreintes 1–6 inchangées).
    pub vie_interieure: ConfigVieInterieure,
    /// Fourrés (sections `[[fourres]]`, étape 5c, deuxième passage) :
    /// enclos à passages étroits, refuges des petites proies. Vide par
    /// défaut : aucun obstacle, comme avant.
    pub fourres: Vec<Fourre>,
    /// Terrain 3D et hydrologie (section `[terrain]`, étape 8b.1) : relief
    /// (montagnes/cols, lacs, rivières/gués). Inactif par défaut.
    pub terrain: crate::terrain::ConfigTerrain,
    /// Cycle jour/nuit et saisons asymétriques (section `[climat]`, étape 8b.1).
    /// Inactif par défaut (`duree_jour = 0`, `amplitude_saison_debit = 0`).
    pub climat: ConfigClimat,
    /// Flore diversifiée et micro-mémoire associative DeltaNet (section `[flore]`,
    /// étape 8b.3a). Inactif par défaut (`actif = false`).
    pub flore: crate::flore::ConfigFlore,
    /// Carapace défensive, canal allié, cri et chasse en meute (section `[social]`,
    /// étape 8b.3b). Inactif par défaut (`actif = false`).
    pub social: crate::social::ConfigSocial,
    /// Faune aérienne : oiseaux, rapaces et vol 3D (section `[vol]`, étape 9a).
    /// Inactif par défaut (`actif = false`).
    pub vol: crate::vol::ConfigVol,
    /// Reproduction sexuée, croisement NEAT et spéciation émergente (section
    /// `[reproduction]`, étape 10a). Inactif par défaut (`actif = false`).
    pub reproduction: crate::reproduction::ConfigReproduction,
    /// Cognition avancée : neuromodulation émotionnelle, camouflage/embuscade
    /// et apprentissage social DeltaNet (section `[cognition]`, étape 10b).
    /// Inactif par défaut (`actif = false`).
    pub cognition: crate::cognition::ConfigCognition,
    /// Écologie avancée : venin, traces olfactives et micro-faune légère
    /// (section `[ecologie]`, étape 10c). Inactif par défaut (`actif = false`).
    pub ecologie: crate::ecologie::ConfigEcologie,
    /// Construction de niche physique : stockage, nids & abris territoriaux
    /// (section `[niche]`, étape 12). Inactif par défaut (`actif = false`).
    pub niche: crate::niche::ConfigNiche,
    /// Communication multi-canaux, proto-langage & transmission culturelle
    /// (section `[culture]`, étape 13). Inactif par défaut (`actif = false`).
    pub culture: crate::culture::ConfigCulture,
    /// Mémoire sociale associative & reconnaissance individuelle (section
    /// `[memoire_sociale]`, étape 17b — Palier 2). Inactif par défaut.
    pub memoire_sociale: crate::memoire_sociale::ConfigMemoireSociale,
    /// Objets manipulables & outils simples (section `[outils]`, étape 17c —
    /// Palier 3). Inactif par défaut.
    pub outils: crate::outils::ConfigOutils,
    /// Mémoire associative interne rapide (*Fast Weights*) & signatures
    /// individuelles perceptibles (section `[memoire_rapide]`, étape 18b — V2.2).
    /// Inactif par défaut.
    pub memoire_rapide: crate::memoire_rapide::ConfigMemoireRapide,
    /// Physique combinatoire unifiée (`ObjetPhysique` + `Prehension`/`Impulsion`/
    /// `Liaison`, section `[objets_physiques]`, étape 18c — V2.3). Inactif par défaut.
    pub objets_physiques: crate::objets_physiques::ConfigObjetsPhysiques,
}

/// Cerveau des créatures créées au démarrage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypeCerveau {
    /// Câblage croisé excitateur : la créature tourne vers la nourriture.
    Braitenberg,
    /// Commandes aléatoires : témoin, même corps et mêmes coûts.
    Hasard,
    /// Commandes nulles : témoin qui mesure le seul coût du métabolisme.
    Immobile,
}

impl TypeCerveau {
    /// Les trois cerveaux, dans l'ordre d'affichage.
    pub const TOUS: [TypeCerveau; 3] = [
        TypeCerveau::Braitenberg,
        TypeCerveau::Hasard,
        TypeCerveau::Immobile,
    ];

    /// Nom tel qu'il s'écrit dans la configuration.
    pub fn nom(self) -> &'static str {
        match self {
            TypeCerveau::Braitenberg => "braitenberg",
            TypeCerveau::Hasard => "hasard",
            TypeCerveau::Immobile => "immobile",
        }
    }
}

impl fmt::Display for TypeCerveau {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.nom())
    }
}

/// Lecture depuis un texte (`"braitenberg"`, `"hasard"` ou `"immobile"`),
/// utilisée par l'option `--cerveau` de l'atelier.
impl std::str::FromStr for TypeCerveau {
    type Err = String;
    fn from_str(texte: &str) -> Result<Self, Self::Err> {
        TypeCerveau::TOUS
            .into_iter()
            .find(|c| c.nom() == texte)
            .ok_or_else(|| {
                format!("cerveau inconnu « {texte} » (attendu : braitenberg, hasard ou immobile)")
            })
    }
}

/// Paramètres des créatures faites à la main (étape 3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigCreatures {
    /// Créatures créées au démarrage.
    pub nombre: u32,
    /// Cerveau de ces créatures.
    pub cerveau: TypeCerveau,
    /// Rayon du corps (u).
    pub rayon: f32,
    /// Masse du corps.
    pub masse: f32,
    /// Énergie de réserve à la naissance.
    pub energie_initiale: f32,
    /// Au-delà de cette énergie de réserve, la créature ne mange plus.
    pub energie_max: f32,
    /// Énergie immobilisée dans le corps : prise dans le réservoir à la
    /// naissance, jamais dépensée, elle devient la carcasse à la mort.
    pub energie_corps: f32,
    /// Métabolisme, par seconde.
    pub cout_base: f32,
    /// Coût d'un déplaceur à pleine poussée, par seconde.
    pub cout_deplaceur: f32,
    /// Coût d'un œil, par seconde.
    pub cout_oeil: f32,
    /// Poussée maximale d'un déplaceur.
    pub force_deplaceur: f32,
    /// Distance de vision (u).
    pub portee_oeil: f32,
    /// Demi-ouverture du cône de vision (radians).
    pub demi_angle_oeil: f32,
    /// Décalage de chaque œil par rapport à l'avant (radians).
    pub angle_oeil: f32,
}

impl Default for ConfigCreatures {
    fn default() -> Self {
        Self {
            nombre: 0,
            cerveau: TypeCerveau::Braitenberg,
            rayon: 1.5,
            masse: 1.0,
            energie_initiale: 50.0,
            energie_max: 150.0,
            energie_corps: 20.0,
            cout_base: 0.5,
            cout_deplaceur: 0.5,
            cout_oeil: 0.05,
            force_deplaceur: 3.0,
            portee_oeil: 15.0,
            demi_angle_oeil: 0.8,
            angle_oeil: 0.5,
        }
    }
}

/// Paramètres de l'évolution (étape 5a, section `[evolution]`). Valeurs par
/// défaut : celles d'Etape-5a.md (§3.3, §4 et §5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigEvolution {
    /// Évolution active : créatures nées avec le génome de départ,
    /// reproduction avec mutations, plancher, archive, prix du cerveau.
    /// Inactive par défaut : les mondes des étapes 2 à 4 restent inchangés.
    /// Quand elle est active, `creatures.nombre` et `creatures.cerveau` sont
    /// ignorés.
    pub actif: bool,

    // --- Reproduction (§5.1) ---
    /// Réserve d'énergie à atteindre pour se reproduire.
    pub seuil_reproduction: f32,
    /// Âge minimal pour se reproduire, en secondes simulées.
    pub age_min_reproduction: f32,
    /// Coût d'une naissance, versé par le parent au réservoir.
    pub cout_reproduction: f32,
    /// Réserve que le parent doit garder une fois le petit payé (étape 5c,
    /// réglage R1 du 2026-12-09) : il ne se reproduit que s'il lui reste au
    /// moins cette énergie. 0 (défaut) : la règle d'avant, il lui suffit
    /// de garder un peu de réserve.
    pub reserve_apres_naissance: f32,

    // --- Population (§5.2) ---
    /// Créatures nées au démarrage, avec le génome de départ.
    pub population_initiale: u32,
    /// Plancher : sous ce nombre, de nouvelles créatures naissent
    /// (réensemencement).
    pub population_min: u32,
    /// Au-delà de ce nombre, plus aucune créature ne se reproduit.
    pub population_max: u32,

    // --- Mutations (§4) ---
    /// Perturber un poids : probabilité par câble.
    pub proba_perturber_poids: f32,
    /// Écart-type du bruit ajouté à un poids.
    pub ecart_type_poids: f32,
    /// Remplacer un poids : probabilité par câble.
    pub proba_remplacer_poids: f32,
    /// Un poids remplacé est tiré dans `[-poids_remplacement_max, +poids_remplacement_max]`.
    pub poids_remplacement_max: f32,
    /// Perturber un biais : probabilité par neurone (sorties et cachés).
    pub proba_perturber_biais: f32,
    /// Écart-type du bruit ajouté à un biais.
    pub ecart_type_biais: f32,
    /// Ajouter un câble : probabilité par génome.
    pub proba_ajouter_cable: f32,
    /// Le poids d'un nouveau câble est tiré dans `[-poids_nouveau_cable_max, +poids_nouveau_cable_max]`.
    pub poids_nouveau_cable_max: f32,
    /// Désactiver un câble : probabilité par génome.
    pub proba_desactiver_cable: f32,
    /// Insérer un neurone : probabilité par génome.
    pub proba_inserer_neurone: f32,
    /// Perturber un gène du corps : probabilité par gène.
    pub proba_perturber_corps: f32,
    /// Écart-type du bruit d'un gène du corps, en fraction de l'étendue de
    /// ses bornes.
    pub ecart_type_corps: f32,
    /// Ajouter une paire d'yeux : probabilité par génome.
    pub proba_ajouter_yeux: f32,
    /// Retirer une paire d'yeux : probabilité par génome.
    pub proba_retirer_yeux: f32,

    // --- Prix du cerveau (§3.3), par seconde ---
    /// Coût d'un neurone caché.
    pub cout_neurone: f32,
    /// Coût d'un câble actif.
    pub cout_cable: f32,

    // --- Plancher par classe (Etape-5b §2.2 et §5.3) ---
    /// Jusqu'à ce temps simulé (s), le plancher peut réensemencer des
    /// génomes à mâchoire (omnivores, carnivores) pris dans l'archive ;
    /// ensuite, il ne prend que des herbivores. 0 (défaut) : jamais, comme
    /// le veut le protocole spontané. Le protocole amorcé met 28 800 (8 h ;
    /// 1 h à l'origine, puis 4 h).
    pub plancher_predateurs_jusqu_a: f32,
    /// Plancher des carnivores (choix B du 2026-12-08) : tant que le temps
    /// simulé est sous `plancher_predateurs_jusqu_a`, s'il y a moins de
    /// `carnivores_min` carnivores vivants, des carnivores naissent par
    /// réensemencement, même si la population totale est au-dessus de
    /// `population_min`. 0 (défaut) : aucun.
    pub carnivores_min: u32,
    /// Plancher d'omnivores (miroir de `carnivores_min`) : tant que le temps
    /// simulé reste inférieur à `plancher_predateurs_jusqu_a`, réensemence
    /// depuis l'archive (ou le départ) si les omnivores tombent sous ce seuil.
    /// `0` par défaut (inactif).
    pub omnivores_min: u32,
    /// Partager la lignée au départ et au plancher des carnivores (étape 5c,
    /// option 2 du 2026-12-12) : les clones d'un même génome de départ
    /// reçoivent le même `fondateur` (l'identifiant du premier clone du
    /// groupe), et un carnivore réensemencé par `carnivores_min` hérite du
    /// `fondateur` de l'archive (ou du premier carnivore de départ) au lieu
    /// de créer une lignée rivale. Faux par défaut : comportement d'avant.
    pub lignee_partagee_depart: bool,
    /// Élaguer les neurones cachés orphelins (sans aucun câble actif) lors des
    /// mutations (stoppe le gonflement neutre de `neurones_caches`). Faux par
    /// défaut pour préserver les empreintes historiques.
    #[serde(default)]
    pub elaguer_neurones_orphelins: bool,
    /// Plafond évolutif de la portée visuelle (≤ `PORTEE_MAX = 50.0`). Par
    /// défaut `25.0` pour préserver strictement les empreintes historiques.
    #[serde(default = "defaut_portee_oeil_max")]
    pub portee_oeil_max: f32,
    /// Probabilité (étape 14a) de créer le jumeau bilatéral miroir d'un câble
    /// ou d'un neurone caché directionnel (`Gauche ↔ Droite`, inversion de
    /// signe sur `CapSignal`/`CapNid`). `0.0` par défaut (inactif, zéro tirage
    /// aléatoire consommé).
    #[serde(default)]
    pub proba_symetriser_circuit: f32,
    /// Probabilité (étape 14a) de dupliquer un neurone caché actif et ses
    /// câbles incidents avec un léger bruit gaussien pour spécialisation
    /// progressive. `0.0` par défaut (inactif, zéro tirage aléatoire consommé).
    #[serde(default)]
    pub proba_dupliquer_module: f32,
}

fn defaut_portee_oeil_max() -> f32 {
    25.0
}

impl Default for ConfigEvolution {
    fn default() -> Self {
        Self {
            actif: false,
            seuil_reproduction: 100.0,
            age_min_reproduction: 5.0,
            cout_reproduction: 10.0,
            reserve_apres_naissance: 0.0,
            population_initiale: 100,
            population_min: 20,
            population_max: 400,
            proba_perturber_poids: 0.1,
            ecart_type_poids: 0.3,
            proba_remplacer_poids: 0.01,
            poids_remplacement_max: 2.0,
            proba_perturber_biais: 0.1,
            ecart_type_biais: 0.2,
            proba_ajouter_cable: 0.15,
            poids_nouveau_cable_max: 1.0,
            proba_desactiver_cable: 0.03,
            proba_inserer_neurone: 0.03,
            proba_perturber_corps: 0.1,
            ecart_type_corps: 0.05,
            proba_ajouter_yeux: 0.02,
            proba_retirer_yeux: 0.02,
            cout_neurone: 0.01,
            cout_cable: 0.005,
            plancher_predateurs_jusqu_a: 0.0,
            carnivores_min: 0,
            omnivores_min: 0,
            lignee_partagee_depart: false,
            elaguer_neurones_orphelins: false,
            portee_oeil_max: 25.0,
            proba_symetriser_circuit: 0.0,
            proba_dupliquer_module: 0.0,
        }
    }
}

/// Paramètres de la prédation (étape 5b, section `[predation]`). Valeurs
/// par défaut : celles d'Etape-5b.md (§3 et §4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigPredation {
    /// Prédation active : trois canaux par œil, mâchoire et régime qui
    /// mutent et comptent. Inactive par défaut : les mondes des étapes 2 à
    /// 5a restent inchangés (un seul canal, le canal nourriture).
    pub actif: bool,
    /// Part de l'énergie d'une proie qu'un carnivore pur assimile (§3.2).
    pub rendement_predation: f32,
    /// Charognes (choix O du 2026-12-08) : une granule de carcasse se
    /// digère comme une plante pour la part herbivore du régime et comme de
    /// la viande pour la part carnivore :
    /// `energie × ((1 − regime) + regime × rendement_predation)`. Sans cela,
    /// comme une granule ordinaire : `energie × (1 − regime)`.
    pub carcasse_comme_viande: bool,
    /// Carcasse = viande pure (étape 5c, 2026-12-12) : une granule de carcasse
    /// se digère uniquement comme de la viande (`rendement_viande(regime)`),
    /// jamais comme une plante (0 % pour un herbivore pur). Faux par défaut.
    pub carcasse_viande_pure: bool,
    /// Spécialisation digestive (étape 5c, 2026-12-12) : met au carré la part
    /// herbivore `(1 − regime)²` et la part carnivore `regime²` pour pénaliser
    /// l'entre-deux omnivore et favoriser la séparation en deux espèces. Faux
    /// par défaut (digestion linéaire).
    pub specialisation_digestive: bool,
    /// Durée de vie d'une granule de carcasse avant pourrissement complet, en
    /// secondes simulées (étape 5c, 2026-12-12). Sa valeur nutritive baisse
    /// linéairement de 100 % à 0 % sur cette durée, puis la carcasse disparaît
    /// et son énergie retourne au réservoir. 0 (défaut) : pas de pourrissement.
    pub duree_carcasse: f32,
    /// Énergie retirée par seconde par une mâchoire de taille 1 (§3.3).
    pub force_morsure: f32,
    /// Distance de morsure au-delà du bord de la cible (§3.3).
    pub portee_machoire: f32,
    /// On ne mord (et on ne voit comme « petite » ou « danger ») que si
    /// `rayon_cible ≤ rayon_mordeur × rapport_taille_max` (§3.3).
    pub rapport_taille_max: f32,
    /// Métabolisme de la mâchoire, par seconde et par unité de taille (§3.4).
    pub cout_machoire: f32,
    /// Supplément du coût d'un œil par canal au-delà du premier (§4).
    pub cout_canal: f32,
    /// Reconnaître les siens (étape 5c, choix 2 du 2026-12-10) : une
    /// créature ne mord pas une créature de sa lignée (même fondateur), et
    /// ne la voit ni comme « petite créature » ni comme « danger ». Faux par
    /// défaut : la règle d'avant.
    pub epargner_sa_lignee: bool,
    /// Variante de `epargner_sa_lignee` (étape 5c, proposition 2 du
    /// 2026-12-12) : une créature n'épargne sa lignée que si l'autre est de
    /// la **même classe** (herbivore, omnivore ou carnivore). Un descendant
    /// de carnivore redevenu herbivore redevient donc mangeable. Faux par
    /// défaut.
    pub epargner_sa_lignee_meme_classe: bool,
    /// Morsure active : module les dégâts de morsure (et conditionne le bonus
    /// d'embuscade) par la poussée motrice vers l'avant du mordeur. Empêche
    /// l'exploit « mine invisible immobile/en recul à 0 câble » tout en
    /// préservant l'embuscade d'un prédateur qui guette puis bondit. Faux par
    /// défaut.
    pub morsure_active: bool,

    // --- Mutations (§3.5) ---
    /// Ajouter une mâchoire : probabilité par génome.
    pub proba_ajouter_machoire: f32,
    /// Retirer la mâchoire : probabilité par génome.
    pub proba_retirer_machoire: f32,
    /// Perturber la taille de la mâchoire : probabilité.
    pub proba_perturber_machoire: f32,
    /// Écart-type de ce bruit, en part de l'étendue des tailles.
    pub ecart_type_machoire: f32,
    /// Perturber le régime : probabilité.
    pub proba_perturber_regime: f32,
    /// Écart-type de ce bruit (le régime va de 0 à 1).
    pub ecart_type_regime: f32,
}

impl Default for ConfigPredation {
    fn default() -> Self {
        Self {
            actif: false,
            // 0,7 à l'origine ; 0,9 depuis le choix C du 2026-12-08 (les
            // prédateurs dépensaient plus qu'ils ne prenaient).
            rendement_predation: 0.9,
            carcasse_comme_viande: true,
            carcasse_viande_pure: false,
            specialisation_digestive: false,
            duree_carcasse: 0.0,
            // 40 à l'origine ; 300 depuis le choix G du 2026-12-08 : à 40,
            // il fallait environ 2 s de contact pour tuer une proie, et les
            // collisions l'écartaient avant.
            force_morsure: 300.0,
            portee_machoire: 0.3,
            // 1 à l'origine ; 0,8 depuis le choix A du 2026-12-08 : une
            // créature de même taille n'est ni mordue ni vue comme proie.
            rapport_taille_max: 0.8,
            // 0,3 à l'origine ; 0,1 depuis le choix J du 2026-12-08 : les
            // prédateurs restaient déficitaires une fois les proies raréfiées.
            cout_machoire: 0.1,
            cout_canal: 0.2,
            epargner_sa_lignee: false,
            epargner_sa_lignee_meme_classe: false,
            morsure_active: false,
            proba_ajouter_machoire: 0.01,
            proba_retirer_machoire: 0.01,
            proba_perturber_machoire: 0.1,
            ecart_type_machoire: 0.05,
            proba_perturber_regime: 0.1,
            ecart_type_regime: 0.05,
        }
    }
}

impl ConfigPredation {
    /// Une créature de rayon `rayon_mordeur`, de lignée `lignee_mordeur` et
    /// de classe `classe_mordeur` peut-elle mordre une créature de rayon
    /// `rayon_victime`, de lignée `lignee_victime` et de classe
    /// `classe_victime` ? Oui si la victime n'est pas plus grosse que
    /// `rayon_mordeur × rapport_taille_max` et n'est pas épargnée par sa
    /// lignée (`epargner_sa_lignee` ou `epargner_sa_lignee_meme_classe`). La
    /// mâchoire et la distance se vérifient à part. Sert à la morsure, aux
    /// canaux « petite créature » et « danger » et au relevé des proies à
    /// portée.
    pub fn peut_mordre(
        &self,
        rayon_mordeur: f32,
        lignee_mordeur: Identifiant,
        classe_mordeur: crate::genome::Classe,
        rayon_victime: f32,
        lignee_victime: Identifiant,
        classe_victime: crate::genome::Classe,
    ) -> bool {
        let epargnee = if self.epargner_sa_lignee_meme_classe {
            lignee_mordeur == lignee_victime && classe_mordeur == classe_victime
        } else if self.epargner_sa_lignee {
            lignee_mordeur == lignee_victime
        } else {
            false
        };
        rayon_victime <= rayon_mordeur * self.rapport_taille_max && !epargnee
    }

    /// Nombre de canaux de chaque œil : 3 avec la prédation (nourriture,
    /// petite créature, danger), 1 sans (nourriture).
    pub fn nombre_canaux(&self) -> usize {
        if self.actif {
            crate::perception::CANAUX.len()
        } else {
            1
        }
    }

    /// Fraction d'énergie assimilée sur une plante (granule ordinaire).
    pub fn rendement_plantes(&self, regime: f32) -> f32 {
        let part = 1.0 - regime;
        if self.specialisation_digestive {
            part * part
        } else {
            part
        }
    }

    /// Fraction d'énergie assimilée sur de la viande (morsure, corps tué, ou
    /// carcasse en viande pure).
    pub fn rendement_viande(&self, regime: f32) -> f32 {
        if self.specialisation_digestive {
            regime * regime * self.rendement_predation
        } else {
            regime * self.rendement_predation
        }
    }

    /// Fraction d'énergie assimilée sur une granule (`carcasse` ou plante).
    pub fn rendement_granule(&self, regime: f32, carcasse: bool) -> f32 {
        if carcasse {
            if self.carcasse_viande_pure {
                self.rendement_viande(regime)
            } else if self.carcasse_comme_viande {
                self.rendement_plantes(regime) + self.rendement_viande(regime)
            } else {
                self.rendement_plantes(regime)
            }
        } else {
            self.rendement_plantes(regime)
        }
    }

    /// Fraîcheur d'une carcasse (dans `[0 ; 1]`) à l'âge `age_secondes` :
    /// 1 au dépôt, puis décroissance linéaire jusqu'à 0 à `duree_carcasse`.
    /// Vaut 1 quand le pourrissement est inactif (`duree_carcasse == 0`).
    pub fn fraicheur_carcasse(&self, age_secondes: f32) -> f32 {
        if self.duree_carcasse <= 0.0 {
            return 1.0;
        }
        (1.0 - age_secondes / self.duree_carcasse).clamp(0.0, 1.0)
    }
}

/// Croissance des petits (étape 5c, choix C, `docs/Etape-5c-croissance.md`).
///
/// Une créature née d'une reproduction a un rayon qui dépend de son âge `a`
/// (en secondes) : `rayon_adulte × (f + (1 − f) × min(a / T, 1))`, où `f`
/// est `fraction_naissance` et `T` est `duree`. Les créatures de départ et
/// réensemencées naissent adultes. Avec `fraction_naissance = 1` (défaut),
/// tout le monde naît adulte : la règle d'avant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigCroissance {
    /// Taille de naissance, en fraction de la taille adulte, dans `]0 ; 1]`.
    pub fraction_naissance: f32,
    /// Temps pour atteindre la taille adulte, en secondes simulées.
    pub duree: f32,
    /// Pendant la croissance, les dépenses d'énergie suivent la taille
    /// actuelle (`rayon_actuel / rayon_adulte`, de `fraction_naissance` à 1).
    /// Faux par défaut : un juvénile paie le coût adulte dès la naissance.
    pub cout_proportionnel: bool,
}

impl Default for ConfigCroissance {
    fn default() -> Self {
        Self {
            fraction_naissance: 1.0,
            duree: 0.0,
            cout_proportionnel: false,
        }
    }
}

impl ConfigCroissance {
    /// La croissance s'applique-t-elle ? Seulement si un petit naît plus
    /// petit que l'adulte.
    pub fn active(&self) -> bool {
        self.fraction_naissance < 1.0
    }

    /// Facteur de taille à l'âge `age_secondes` : `fraction_naissance` à la
    /// naissance, puis en ligne droite jusqu'à 1 à `duree`, et 1 ensuite.
    pub fn facteur(&self, age_secondes: f32) -> f32 {
        if !self.active() || age_secondes >= self.duree {
            return 1.0;
        }
        let f = self.fraction_naissance;
        f + (1.0 - f) * (age_secondes / self.duree)
    }
}

/// Vieillissement des créatures (étape 5c, sénescence progressive).
///
/// Tant que `debut == 0` (défaut), le vieillissement est inactif et les mondes
/// existants sont inchangés. Passé `debut` secondes simulées :
/// - le métabolisme (toutes les dépenses d'énergie) est multiplié par
///   `1 + (age - debut) / periode_metabolisme` si `periode_metabolisme > 0` ;
/// - la force effective des déplaceurs décroît linéairement de 1 à `force_min`
///   sur `duree_affaiblissement` secondes si `duree_affaiblissement > 0`.
///
/// L'énergie dépensée retourne au réservoir : le cycle fermé est préservé.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigVieillissement {
    /// Âge (en secondes simulées) à partir duquel la sénescence commence.
    /// 0 (défaut) : inactif.
    pub debut: f32,
    /// Durée (en secondes) pour un doublement (+100 %) du métabolisme après
    /// `debut`. 0 : pas d'augmentation du métabolisme.
    pub periode_metabolisme: f32,
    /// Durée (en secondes) après `debut` sur laquelle la force des déplaceurs
    /// décroît linéairement de 1 à `force_min`. 0 : pas de perte de force.
    pub duree_affaiblissement: f32,
    /// Fraction minimale de force des déplaceurs en fin de vie, dans `]0 ; 1]`.
    pub force_min: f32,
    /// Faire varier l'âge de début du vieillissement selon la taille adulte
    /// (`debut × rayon_adulte²`, soit `debut` pour un rayon 1,0 et 2,25 × `debut`
    /// pour un rayon 1,5). Faux par défaut : même âge `debut` pour tous.
    pub selon_taille: bool,
}

impl Default for ConfigVieillissement {
    fn default() -> Self {
        Self {
            debut: 0.0,
            periode_metabolisme: 0.0,
            duree_affaiblissement: 0.0,
            force_min: 1.0,
            selon_taille: false,
        }
    }
}

impl ConfigVieillissement {
    /// Le vieillissement a-t-il au moins un effet actif ?
    pub fn actif(&self) -> bool {
        self.debut > 0.0
            && (self.periode_metabolisme > 0.0
                || (self.duree_affaiblissement > 0.0 && self.force_min < 1.0))
    }

    /// Âge de début effectif du vieillissement pour une créature de rayon
    /// adulte `rayon_adulte`.
    pub fn debut_effectif(&self, rayon_adulte: f32) -> f32 {
        if self.selon_taille {
            self.debut * rayon_adulte * rayon_adulte
        } else {
            self.debut
        }
    }

    /// Multiplicateur des dépenses énergétiques à l'âge `age_secondes`.
    pub fn facteur_metabolisme(&self, age_secondes: f32, rayon_adulte: f32) -> f32 {
        let debut = self.debut_effectif(rayon_adulte);
        if debut <= 0.0 || self.periode_metabolisme <= 0.0 || age_secondes <= debut {
            return 1.0;
        }
        1.0 + (age_secondes - debut) / self.periode_metabolisme
    }

    /// Multiplicateur de la force des déplaceurs à l'âge `age_secondes`.
    pub fn facteur_force(&self, age_secondes: f32, rayon_adulte: f32) -> f32 {
        let debut = self.debut_effectif(rayon_adulte);
        if debut <= 0.0
            || self.duree_affaiblissement <= 0.0
            || self.force_min >= 1.0
            || age_secondes <= debut
        {
            return 1.0;
        }
        let p = ((age_secondes - debut) / self.duree_affaiblissement).min(1.0);
        1.0 - (1.0 - self.force_min) * p
    }
}

/// Vie intérieure des créatures (étape 7a) : trois états internes (`faim`,
/// `peur`, `fatigue`) dans `[0 ; 1]`, fournis comme entrées du cerveau, et
/// essoufflement physique quand la créature sprinte longtemps.
///
/// Inactif par défaut (`actif = false`) : les mondes des étapes 1 à 6 restent
/// strictement inchangés.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigVieInterieure {
    /// Active les 3 entrées internes (`faim`, `peur`, `fatigue`) et l'effet
    /// d'essoufflement de la fatigue. Faux par défaut.
    pub actif: bool,
    /// Constante de temps de décroissance de la peur, en secondes simulées
    /// (défaut : 6,0 s, demi-vie ≈ 4,2 s).
    pub duree_peur: f32,
    /// Effort moteur moyen au-delà duquel la fatigue monte, dans `]0 ; 1[`
    /// (défaut : 0,5). En dessous, la créature récupère.
    pub seuil_effort_fatigue: f32,
    /// Temps de sprint à fond (`effort = 1`) pour passer de fatigue 0 à 1,
    /// en secondes simulées (défaut : 12,0 s).
    pub duree_sprint: f32,
    /// Temps de repos complet (`effort = 0`) pour passer de fatigue 1 à 0,
    /// en secondes simulées (défaut : 8,0 s).
    pub duree_repos: f32,
    /// Réduction maximale de la poussée des déplaceurs à fatigue = 1, dans
    /// `[0 ; 1[` (défaut : 0,30, soit −30 %).
    pub penalite_fatigue: f32,
    /// Active la mémoire récurrente multi-échelles CTRNN (étape 7b) :
    /// neurones cachés à constante de temps `τ_i` évolutive et connexions
    /// récurrentes autorisées entre neurones cachés. Faux par défaut.
    pub memoire_recurrente: bool,
    /// Constante de temps minimale `τ_min` d'un neurone caché CTRNN, en
    /// secondes simulées (défaut : 0,05 s, réflexes rapides).
    pub tau_min: f32,
    /// Constante de temps maximale `τ_max` d'un neurone caché CTRNN, en
    /// secondes simulées (défaut : 120,0 s, mémoire de saison / territoire).
    pub tau_max: f32,
    /// Probabilité de muter `τ` pour chaque neurone caché (défaut : 0,10).
    pub proba_perturber_tau: f32,
    /// Écart-type gaussien en échelle logarithmique pour la mutation de `τ`
    /// (`tau *= exp(N(0, ecart_type_log_tau))`, défaut : 0,50).
    pub ecart_type_log_tau: f32,
    /// Part des ajouts de câbles réservée aux connexions récurrentes
    /// `cache → cache` en mode CTRNN, dans `[0 ; 1]` (défaut : 0,20). Évite
    /// que le nombre quadratique de paires `cache × cache` ne noie les câbles
    /// sensori-moteurs quand le nombre de neurones cachés grandit.
    pub proba_cable_recurrent: f32,
    /// Amplitude maximale du poids initial d'un nouveau câble récurrent
    /// `cache → cache` en mode CTRNN (défaut : 0,25, plus doux que `1,0` pour
    /// ne pas déstabiliser un cerveau fonctionnel dès l'apparition d'une boucle).
    pub poids_initial_recurrent_max: f32,
}

impl Default for ConfigVieInterieure {
    fn default() -> Self {
        Self {
            actif: false,
            duree_peur: 6.0,
            seuil_effort_fatigue: 0.5,
            duree_sprint: 12.0,
            duree_repos: 8.0,
            penalite_fatigue: 0.30,
            memoire_recurrente: false,
            tau_min: 0.05,
            tau_max: 120.0,
            proba_perturber_tau: 0.10,
            ecart_type_log_tau: 0.50,
            proba_cable_recurrent: 0.20,
            poids_initial_recurrent_max: 0.25,
        }
    }
}

impl ConfigVieInterieure {
    /// Nombre d'entrées internes ajoutées au cerveau : 3 si actif, 0 sinon.
    pub fn nombre_entrees(&self) -> usize {
        if self.actif { 3 } else { 0 }
    }

    /// Multiplicateur de poussée des déplaceurs pour un niveau de `fatigue`
    /// dans `[0 ; 1]`.
    #[inline]
    pub fn facteur_force(&self, fatigue: f32) -> f32 {
        if !self.actif || self.penalite_fatigue <= 0.0 {
            return 1.0;
        }
        1.0 - self.penalite_fatigue * fatigue.clamp(0.0, 1.0)
    }
}

/// Cycle jour/nuit et saisons asymétriques (section `[climat]`, étape 8b.1).
///
/// Inactif par défaut (`duree_jour = 0.0`, `amplitude_saison_debit = 0.0`) :
/// les empreintes des étapes 1 à 8a restent strictement inchangées.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigClimat {
    /// Durée d'un cycle jour/nuit complet, en secondes simulées (0 = inactif).
    pub duree_jour: f32,
    /// Éclairement minimal à minuit, dans `]0 ; 1]` (défaut : 0,35).
    /// Un individu purement diurne voit sa portée réduite à ce facteur la nuit.
    pub lumiere_nuit_min: f32,
    /// Perte fractionnaire de portée en plein midi pour un individu purement
    /// nocturne (`vision_nocturne = 1`), dans `[0 ; 0,9]` (défaut : 0,60 →
    /// ébloui à 40 % à midi, 100 % à minuit : empêche un « super-œil » 24 h/24).
    pub eblouissement_jour: f32,
    /// Coût métabolique supplémentaire de froid à minuit (comme `cout_froid_nord`,
    /// modulé par `1 / r²`, défaut : 0,35).
    pub froid_nuit: f32,
    /// Surcoût métabolique fractionnaire des yeux pour `vision_nocturne = 1`
    /// (défaut : 0,35, soit +35 % sur le coût des yeux).
    pub cout_vision_nocturne: f32,
    /// Probabilité de muter `vision_nocturne` quand `duree_jour > 0` (défaut : 0,10).
    pub proba_perturber_vision_nocturne: f32,
    /// Écart-type gaussien de mutation de `vision_nocturne` (défaut : 0,08).
    pub ecart_type_vision_nocturne: f32,
    /// Amplitude de modulation saisonnière du débit de nourriture dans `[0 ; 0,9]`
    /// (0 = saisons symétriques ; ex. 0,35 → de 65 % en hiver à 135 % en été).
    pub amplitude_saison_debit: f32,
}

impl Default for ConfigClimat {
    fn default() -> Self {
        Self {
            duree_jour: 0.0,
            lumiere_nuit_min: 0.35,
            eblouissement_jour: 0.60,
            froid_nuit: 0.35,
            cout_vision_nocturne: 0.35,
            proba_perturber_vision_nocturne: 0.10,
            ecart_type_vision_nocturne: 0.08,
            amplitude_saison_debit: 0.0,
        }
    }
}

impl ConfigClimat {
    /// Phase dans `[0 ; 1[` du cycle jour/nuit (`0.0` = aube, `0.25` = midi,
    /// `0.5` = crépuscule, `0.75` = minuit). Renvoie `0.25` (plein jour) si inactif.
    #[inline]
    pub fn phase_jour(&self, temps_s: f64) -> f32 {
        if self.duree_jour <= 0.0 {
            return 0.25;
        }
        (temps_s / f64::from(self.duree_jour)).rem_euclid(1.0) as f32
    }

    /// Éclairement ambiant dans `[lumiere_nuit_min ; 1.0]` (`1.0` si inactif).
    #[inline]
    pub fn lumiere(&self, temps_s: f64) -> f32 {
        if self.duree_jour <= 0.0 {
            return 1.0;
        }
        let phase = self.phase_jour(temps_s);
        let onde = 0.5 * (1.0 + (phase * std::f32::consts::TAU).sin());
        self.lumiere_nuit_min + (1.0 - self.lumiere_nuit_min) * onde
    }

    /// Facteur de portée effective d'un œil pour un gène `vision_nocturne ∈ [0 ; 1]`.
    ///
    /// Compromis biologique réel :
    /// - diurne (`0`) : `1,0` à midi, `lumiere_nuit_min` à minuit ;
    /// - nocturne (`1`) : `1,0` à minuit, `1 - eblouissement_jour` à midi (ébloui).
    #[inline]
    pub fn facteur_vue(&self, lumiere: f32, vision_nocturne: f32) -> f32 {
        if self.duree_jour <= 0.0 {
            return 1.0;
        }
        let v = vision_nocturne.clamp(0.0, 1.0);
        let denom = (1.0 - self.lumiere_nuit_min).max(1e-4);
        let jour_norm = ((lumiere - self.lumiere_nuit_min) / denom).clamp(0.0, 1.0);
        let vue_diurne = lumiere;
        let vue_nocturne = (1.0 - self.eblouissement_jour * jour_norm).clamp(0.10, 1.0);
        (vue_diurne * (1.0 - v) + vue_nocturne * v).clamp(0.05, 1.0)
    }

    /// Facteur multiplicatif du débit de nourriture selon la saison (`1.0` si inactif).
    #[inline]
    pub fn facteur_saison_debit(&self, temps_s: f64, periode_saison: f32) -> f32 {
        if self.amplitude_saison_debit <= 0.0 || periode_saison <= 0.0 {
            return 1.0;
        }
        let phase = (temps_s / f64::from(periode_saison)).rem_euclid(1.0) as f32;
        (1.0 + self.amplitude_saison_debit * (phase * std::f32::consts::TAU).sin()).max(0.05)
    }
}

impl Default for ConfigMonde {
    fn default() -> Self {
        Self {
            graine: 42,
            largeur: 200.0,
            hauteur: 200.0,
            pas_de_temps: 0.0333333,
            energie_totale_max: 10000.0,
            debit_nourriture: 5.0,
            energie_par_granule: 10.0,
            granules_initiales: 200,
            gradient_nord_sud: 0.0,
            periode_saison_nourriture: 0.0,
            cout_froid_nord: 0.0,
            rayon_granule: 0.5,
            frottement: 2.0,
            frottement_angulaire: 4.0,
            restitution_murs: 0.3,
            taille_cellule_grille: 4.0,
            billes_essai: 0,
            creatures: ConfigCreatures::default(),
            evolution: ConfigEvolution::default(),
            predation: ConfigPredation::default(),
            croissance: ConfigCroissance::default(),
            vieillissement: ConfigVieillissement::default(),
            vie_interieure: ConfigVieInterieure::default(),
            fourres: Vec::new(),
            terrain: crate::terrain::ConfigTerrain::default(),
            climat: ConfigClimat::default(),
            flore: crate::flore::ConfigFlore::default(),
            social: crate::social::ConfigSocial::default(),
            vol: crate::vol::ConfigVol::default(),
            reproduction: crate::reproduction::ConfigReproduction::default(),
            cognition: crate::cognition::ConfigCognition::default(),
            ecologie: crate::ecologie::ConfigEcologie::default(),
            niche: crate::niche::ConfigNiche::default(),
            culture: crate::culture::ConfigCulture::default(),
            memoire_sociale: crate::memoire_sociale::ConfigMemoireSociale::default(),
            outils: crate::outils::ConfigOutils::default(),
            memoire_rapide: crate::memoire_rapide::ConfigMemoireRapide::default(),
            objets_physiques: crate::objets_physiques::ConfigObjetsPhysiques::default(),
        }
    }
}

/// Configuration refusée : la liste de tous les problèmes trouvés.
#[derive(Debug, Clone, PartialEq)]
pub struct ErreurConfig {
    pub problemes: Vec<String>,
}

impl fmt::Display for ErreurConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, probleme) in self.problemes.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "- {probleme}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ErreurConfig {}

impl ConfigMonde {
    /// Nombre total de canaux par œil dans ce monde : `1` sans prédation,
    /// `3` avec prédation seule, `4` avec prédation + `[social]` (ajout du
    /// canal `Allie`).
    pub fn nombre_canaux(&self) -> usize {
        self.predation.nombre_canaux() + usize::from(self.social.actif && self.predation.actif)
    }

    /// Nombre de sorties du cerveau dans ce monde : `2` (déplaceurs gauche et
    /// droit) par défaut, `+1` avec `[social]` (`Cri`), `+1` avec `[niche]`
    /// (`Niche`), `+2` avec `[culture]` (`SignalA`, `SignalB`), `+1` avec
    /// `[outils]` (`ActionOutil`).
    pub fn nombre_sorties(&self) -> usize {
        2 + self.social.sorties_supplementaires()
            + self.niche.sorties_supplementaires()
            + self.culture.sorties_supplementaires()
            + self.outils.sorties_supplementaires()
            + self.memoire_rapide.sorties_supplementaires()
            + self.objets_physiques.sorties_supplementaires()
    }

    /// Vérifie que la configuration est utilisable. Renvoie tous les
    /// problèmes d'un coup, avec des messages en français.
    pub fn valider(&self) -> Result<(), ErreurConfig> {
        let mut problemes = Vec::new();

        // `!is_finite()` refuse aussi NaN et l'infini.
        let mut strictement_positif = |nom: &str, valeur: f32| {
            if !valeur.is_finite() || valeur <= 0.0 {
                problemes.push(format!(
                    "{nom} doit être un nombre strictement positif (valeur actuelle : {valeur})"
                ));
            }
        };
        strictement_positif("largeur", self.largeur);
        strictement_positif("hauteur", self.hauteur);
        strictement_positif("pas_de_temps", self.pas_de_temps);
        strictement_positif("energie_par_granule", self.energie_par_granule);
        strictement_positif("rayon_granule", self.rayon_granule);
        strictement_positif("taille_cellule_grille", self.taille_cellule_grille);

        let mut positif_ou_nul = |nom: &str, valeur: f32| {
            if !valeur.is_finite() || valeur < 0.0 {
                problemes.push(format!(
                    "{nom} doit être un nombre positif ou nul (valeur actuelle : {valeur})"
                ));
            }
        };
        positif_ou_nul("energie_totale_max", self.energie_totale_max);
        positif_ou_nul("debit_nourriture", self.debit_nourriture);
        positif_ou_nul("cout_froid_nord", self.cout_froid_nord);
        positif_ou_nul("frottement", self.frottement);
        positif_ou_nul("frottement_angulaire", self.frottement_angulaire);

        // Étape 5c : au-delà de 1, la densité deviendrait négative au nord.
        if !(self.gradient_nord_sud >= 0.0 && self.gradient_nord_sud < 1.0) {
            problemes.push(format!(
                "gradient_nord_sud doit être compris entre 0 (inclus) et 1 (exclu) \
                 (valeur actuelle : {})",
                self.gradient_nord_sud
            ));
        }
        if !self.periode_saison_nourriture.is_finite() || self.periode_saison_nourriture < 0.0 {
            problemes.push(format!(
                "periode_saison_nourriture doit être positif ou nul (valeur actuelle : {})",
                self.periode_saison_nourriture
            ));
        }

        let c = &self.creatures;
        strictement_positif_dans(&mut problemes, "creatures.rayon", c.rayon);
        strictement_positif_dans(&mut problemes, "creatures.masse", c.masse);
        strictement_positif_dans(
            &mut problemes,
            "creatures.energie_initiale",
            c.energie_initiale,
        );
        strictement_positif_dans(&mut problemes, "creatures.portee_oeil", c.portee_oeil);
        for (nom, valeur) in [
            ("creatures.energie_corps", c.energie_corps),
            ("creatures.cout_base", c.cout_base),
            ("creatures.cout_deplaceur", c.cout_deplaceur),
            ("creatures.cout_oeil", c.cout_oeil),
            ("creatures.force_deplaceur", c.force_deplaceur),
        ] {
            if !valeur.is_finite() || valeur < 0.0 {
                problemes.push(format!(
                    "{nom} doit être un nombre positif ou nul (valeur actuelle : {valeur})"
                ));
            }
        }
        if !c.energie_max.is_finite() || c.energie_max < c.energie_initiale {
            problemes.push(format!(
                "creatures.energie_max doit être au moins égale à creatures.energie_initiale \
                 (valeurs actuelles : {} et {})",
                c.energie_max, c.energie_initiale
            ));
        }
        if !(c.demi_angle_oeil > 0.0 && c.demi_angle_oeil <= std::f32::consts::PI) {
            problemes.push(format!(
                "creatures.demi_angle_oeil doit être compris entre 0 (exclu) et π (valeur actuelle : {})",
                c.demi_angle_oeil
            ));
        }
        if !c.angle_oeil.is_finite() {
            problemes.push(format!(
                "creatures.angle_oeil doit être un nombre fini (valeur actuelle : {})",
                c.angle_oeil
            ));
        }

        valider_evolution(&mut problemes, &self.evolution, c);

        if !(0.0..=1.0).contains(&self.restitution_murs) {
            problemes.push(format!(
                "restitution_murs doit être comprise entre 0 et 1 (valeur actuelle : {})",
                self.restitution_murs
            ));
        }

        // Le monde doit pouvoir contenir la plus grande entité.
        let mut plus_grand_rayon = self.rayon_granule.max(RAYON_BILLE);
        if c.nombre > 0 && c.rayon.is_finite() {
            plus_grand_rayon = plus_grand_rayon.max(c.rayon);
        }
        if self.evolution.actif {
            plus_grand_rayon = plus_grand_rayon.max(crate::genome::RAYON_MAX);
        }
        let plus_grand_diametre = 2.0 * plus_grand_rayon;
        if self.largeur > 0.0
            && self.hauteur > 0.0
            && (self.largeur <= plus_grand_diametre || self.hauteur <= plus_grand_diametre)
        {
            problemes.push(format!(
                "le monde ({} × {}) est trop petit : largeur et hauteur doivent dépasser {plus_grand_diametre} \
                 (diamètre de la plus grande entité)",
                self.largeur, self.hauteur
            ));
        }

        valider_predation(&mut problemes, &self.predation);
        valider_croissance(&mut problemes, &self.croissance);
        valider_vieillissement(&mut problemes, &self.vieillissement);
        valider_vie_interieure(&mut problemes, &self.vie_interieure);
        valider_terrain(&mut problemes, &self.terrain);
        valider_climat(&mut problemes, &self.climat);
        if let Err(msg) = self.flore.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.social.valider() {
            problemes.push(msg);
        }
        if self.social.actif && !self.predation.actif {
            problemes.push("social.actif nécessite predation.actif = true".to_string());
        }
        if let Err(msg) = self.vol.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.reproduction.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.cognition.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.ecologie.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.niche.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.culture.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.memoire_sociale.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.outils.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.memoire_rapide.valider() {
            problemes.push(msg);
        }
        if let Err(msg) = self.objets_physiques.valider() {
            problemes.push(msg);
        }

        // Fourrés : chacun dans le monde et bien formé, aucun chevauchement.
        for (rang, fourre) in self.fourres.iter().enumerate() {
            problemes.extend(fourre.problemes(rang, self.largeur, self.hauteur));
            for (autre_rang, autre) in self.fourres.iter().enumerate().skip(rang + 1) {
                if fourre.chevauche(autre) {
                    problemes.push(format!(
                        "fourres[{rang}] et fourres[{autre_rang}] se chevauchent"
                    ));
                }
            }
        }

        if problemes.is_empty() {
            Ok(())
        } else {
            Err(ErreurConfig { problemes })
        }
    }
}

fn valider_vie_interieure(problemes: &mut Vec<String>, v: &ConfigVieInterieure) {
    for (nom, valeur) in [
        ("vie_interieure.duree_peur", v.duree_peur),
        ("vie_interieure.duree_sprint", v.duree_sprint),
        ("vie_interieure.duree_repos", v.duree_repos),
    ] {
        if !valeur.is_finite() || valeur <= 0.0 {
            problemes.push(format!(
                "{nom} doit être strictement positif (valeur actuelle : {valeur})"
            ));
        }
    }
    if !v.seuil_effort_fatigue.is_finite()
        || v.seuil_effort_fatigue <= 0.0
        || v.seuil_effort_fatigue >= 1.0
    {
        problemes.push(format!(
            "vie_interieure.seuil_effort_fatigue doit être strictement entre 0 et 1 (valeur actuelle : {})",
            v.seuil_effort_fatigue
        ));
    }
    if !v.penalite_fatigue.is_finite() || !(0.0..1.0).contains(&v.penalite_fatigue) {
        problemes.push(format!(
            "vie_interieure.penalite_fatigue doit être dans [0, 1[ (valeur actuelle : {})",
            v.penalite_fatigue
        ));
    }
    if !v.tau_min.is_finite() || v.tau_min <= 0.0 {
        problemes.push(format!(
            "vie_interieure.tau_min doit être strictement positif (valeur actuelle : {})",
            v.tau_min
        ));
    }
    if !v.tau_max.is_finite() || v.tau_max < v.tau_min {
        problemes.push(format!(
            "vie_interieure.tau_max ({}) doit être supérieur ou égal à tau_min ({})",
            v.tau_max, v.tau_min
        ));
    }
    if !(0.0..=1.0).contains(&v.proba_perturber_tau) {
        problemes.push(format!(
            "vie_interieure.proba_perturber_tau doit être entre 0 et 1 (valeur actuelle : {})",
            v.proba_perturber_tau
        ));
    }
    if !v.ecart_type_log_tau.is_finite() || v.ecart_type_log_tau < 0.0 {
        problemes.push(format!(
            "vie_interieure.ecart_type_log_tau doit être positif ou nul (valeur actuelle : {})",
            v.ecart_type_log_tau
        ));
    }
    if !(0.0..=1.0).contains(&v.proba_cable_recurrent) {
        problemes.push(format!(
            "vie_interieure.proba_cable_recurrent doit être entre 0 et 1 (valeur actuelle : {})",
            v.proba_cable_recurrent
        ));
    }
    if !v.poids_initial_recurrent_max.is_finite() || v.poids_initial_recurrent_max < 0.0 {
        problemes.push(format!(
            "vie_interieure.poids_initial_recurrent_max doit être positif ou nul (valeur actuelle : {})",
            v.poids_initial_recurrent_max
        ));
    }
}

fn valider_terrain(problemes: &mut Vec<String>, t: &crate::terrain::ConfigTerrain) {
    if t.resolution < 8 || t.resolution > 256 {
        problemes.push(format!(
            "terrain.resolution doit être comprise entre 8 et 256 (valeur actuelle : {})",
            t.resolution
        ));
    }
    if !t.hauteur_max.is_finite() || t.hauteur_max <= 0.0 {
        problemes.push(format!(
            "terrain.hauteur_max doit être strictement positif (valeur actuelle : {})",
            t.hauteur_max
        ));
    }
    if !t.niveau_eau.is_finite() {
        problemes.push("terrain.niveau_eau doit être un nombre fini".to_string());
    }
    if !t.seuil_pente_bloquant.is_finite() || t.seuil_pente_bloquant <= 0.0 {
        problemes.push(format!(
            "terrain.seuil_pente_bloquant doit être strictement positif (valeur actuelle : {})",
            t.seuil_pente_bloquant
        ));
    }
    if !t.cout_pente.is_finite() || t.cout_pente < 0.0 {
        problemes.push(format!(
            "terrain.cout_pente doit être positif ou nul (valeur actuelle : {})",
            t.cout_pente
        ));
    }
    if !t.patchs_nourriture.is_finite() || !(0.0..=1.0).contains(&t.patchs_nourriture) {
        problemes.push(format!(
            "terrain.patchs_nourriture doit être dans [0 ; 1] (valeur actuelle : {})",
            t.patchs_nourriture
        ));
    }
    if !t.fertilite_aquatique.is_finite() || !(0.0..=1.0).contains(&t.fertilite_aquatique) {
        problemes.push("terrain.fertilite_aquatique doit être dans [0 ; 1]".to_string());
    }
    if !t.seuil_terrestre.is_finite()
        || !t.seuil_aquatique.is_finite()
        || t.seuil_terrestre < 0.0
        || t.seuil_aquatique > 1.0
        || t.seuil_terrestre >= t.seuil_aquatique
    {
        problemes.push(
            "terrain.seuil_terrestre et seuil_aquatique doivent vérifier 0 <= seuil_terrestre < seuil_aquatique <= 1"
                .to_string(),
        );
    }
    if !t.proba_perturber_aquatique.is_finite()
        || !(0.0..=1.0).contains(&t.proba_perturber_aquatique)
    {
        problemes.push("terrain.proba_perturber_aquatique doit être dans [0 ; 1]".to_string());
    }
    if !t.ecart_type_aquatique.is_finite() || t.ecart_type_aquatique < 0.0 {
        problemes.push("terrain.ecart_type_aquatique doit être ≥ 0".to_string());
    }
}

fn valider_climat(problemes: &mut Vec<String>, c: &ConfigClimat) {
    if !c.duree_jour.is_finite() || c.duree_jour < 0.0 {
        problemes.push(format!(
            "climat.duree_jour doit être positif ou nul (valeur actuelle : {})",
            c.duree_jour
        ));
    }
    if !(c.lumiere_nuit_min > 0.0 && c.lumiere_nuit_min <= 1.0) {
        problemes.push(format!(
            "climat.lumiere_nuit_min doit être dans ]0 ; 1] (valeur actuelle : {})",
            c.lumiere_nuit_min
        ));
    }
    if !c.eblouissement_jour.is_finite() || !(0.0..=0.9).contains(&c.eblouissement_jour) {
        problemes.push(format!(
            "climat.eblouissement_jour doit être dans [0 ; 0,9] (valeur actuelle : {})",
            c.eblouissement_jour
        ));
    }
    for (nom, val) in [
        ("climat.froid_nuit", c.froid_nuit),
        ("climat.cout_vision_nocturne", c.cout_vision_nocturne),
        (
            "climat.ecart_type_vision_nocturne",
            c.ecart_type_vision_nocturne,
        ),
    ] {
        if !val.is_finite() || val < 0.0 {
            problemes.push(format!(
                "{nom} doit être positif ou nul (valeur actuelle : {val})"
            ));
        }
    }
    if !(0.0..=1.0).contains(&c.proba_perturber_vision_nocturne) {
        problemes.push(format!(
            "climat.proba_perturber_vision_nocturne doit être entre 0 et 1 (valeur actuelle : {})",
            c.proba_perturber_vision_nocturne
        ));
    }
    if !(0.0..=0.9).contains(&c.amplitude_saison_debit) {
        problemes.push(format!(
            "climat.amplitude_saison_debit doit être entre 0 et 0,9 (valeur actuelle : {})",
            c.amplitude_saison_debit
        ));
    }
}

fn valider_predation(problemes: &mut Vec<String>, p: &ConfigPredation) {
    for (nom, valeur) in [
        ("predation.proba_ajouter_machoire", p.proba_ajouter_machoire),
        ("predation.proba_retirer_machoire", p.proba_retirer_machoire),
        (
            "predation.proba_perturber_machoire",
            p.proba_perturber_machoire,
        ),
        ("predation.proba_perturber_regime", p.proba_perturber_regime),
        ("predation.rendement_predation", p.rendement_predation),
    ] {
        if !(0.0..=1.0).contains(&valeur) {
            problemes.push(format!(
                "{nom} doit être entre 0 et 1 (valeur actuelle : {valeur})"
            ));
        }
    }
    for (nom, valeur) in [
        ("predation.force_morsure", p.force_morsure),
        ("predation.portee_machoire", p.portee_machoire),
        ("predation.cout_machoire", p.cout_machoire),
        ("predation.cout_canal", p.cout_canal),
        ("predation.ecart_type_machoire", p.ecart_type_machoire),
        ("predation.ecart_type_regime", p.ecart_type_regime),
        ("predation.duree_carcasse", p.duree_carcasse),
    ] {
        if !valeur.is_finite() || valeur < 0.0 {
            problemes.push(format!(
                "{nom} doit être un nombre positif ou nul (valeur actuelle : {valeur})"
            ));
        }
    }
    if !p.rapport_taille_max.is_finite() || p.rapport_taille_max <= 0.0 {
        problemes.push(format!(
            "predation.rapport_taille_max doit être strictement positif (valeur actuelle : {})",
            p.rapport_taille_max
        ));
    }
}

/// Vérifie la section `[croissance]` : une fraction dans `]0 ; 1]`, une
/// durée positive ou nulle, et strictement positive si les petits naissent
/// plus petits que l'adulte (sinon ils ne grandiraient jamais).
fn valider_croissance(problemes: &mut Vec<String>, c: &ConfigCroissance) {
    if !(c.fraction_naissance > 0.0 && c.fraction_naissance <= 1.0) {
        problemes.push(format!(
            "croissance.fraction_naissance doit être comprise entre 0 (exclu) et 1 (inclus) \
             (valeur actuelle : {})",
            c.fraction_naissance
        ));
    }
    if !c.duree.is_finite() || c.duree < 0.0 {
        problemes.push(format!(
            "croissance.duree doit être un nombre positif ou nul (valeur actuelle : {})",
            c.duree
        ));
    } else if c.active() && c.duree <= 0.0 {
        problemes.push(format!(
            "croissance.duree doit être strictement positive quand \
             croissance.fraction_naissance est sous 1 (valeurs actuelles : {} et {})",
            c.duree, c.fraction_naissance
        ));
    }
}

/// Vérifie la section `[vieillissement]`.
fn valider_vieillissement(problemes: &mut Vec<String>, v: &ConfigVieillissement) {
    for (nom, valeur) in [
        ("vieillissement.debut", v.debut),
        ("vieillissement.periode_metabolisme", v.periode_metabolisme),
        (
            "vieillissement.duree_affaiblissement",
            v.duree_affaiblissement,
        ),
    ] {
        if !valeur.is_finite() || valeur < 0.0 {
            problemes.push(format!(
                "{nom} doit être un nombre positif ou nul (valeur actuelle : {valeur})"
            ));
        }
    }
    if !(v.force_min > 0.0 && v.force_min <= 1.0) {
        problemes.push(format!(
            "vieillissement.force_min doit être comprise entre 0 (exclu) et 1 (inclus) \
             (valeur actuelle : {})",
            v.force_min
        ));
    }
    if v.debut > 0.0 && v.force_min < 1.0 && v.duree_affaiblissement <= 0.0 {
        problemes.push(format!(
            "vieillissement.duree_affaiblissement doit être strictement positive quand \
             vieillissement.force_min est sous 1 (valeurs actuelles : {} et {})",
            v.duree_affaiblissement, v.force_min
        ));
    }
}

/// Vérifie la section `[evolution]`. Si l'évolution est active, le corps de
/// `[creatures]` (celui du génome de départ) doit aussi respecter les
/// bornes des gènes.
fn valider_evolution(problemes: &mut Vec<String>, e: &ConfigEvolution, c: &ConfigCreatures) {
    for (nom, valeur) in [
        ("evolution.proba_perturber_poids", e.proba_perturber_poids),
        ("evolution.proba_remplacer_poids", e.proba_remplacer_poids),
        ("evolution.proba_perturber_biais", e.proba_perturber_biais),
        ("evolution.proba_ajouter_cable", e.proba_ajouter_cable),
        ("evolution.proba_desactiver_cable", e.proba_desactiver_cable),
        ("evolution.proba_inserer_neurone", e.proba_inserer_neurone),
        ("evolution.proba_perturber_corps", e.proba_perturber_corps),
        ("evolution.proba_ajouter_yeux", e.proba_ajouter_yeux),
        ("evolution.proba_retirer_yeux", e.proba_retirer_yeux),
        (
            "evolution.proba_symetriser_circuit",
            e.proba_symetriser_circuit,
        ),
        ("evolution.proba_dupliquer_module", e.proba_dupliquer_module),
    ] {
        if !(0.0..=1.0).contains(&valeur) {
            problemes.push(format!(
                "{nom} est une probabilité : elle doit être comprise entre 0 et 1 (valeur actuelle : {valeur})"
            ));
        }
    }
    for (nom, valeur) in [
        ("evolution.seuil_reproduction", e.seuil_reproduction),
        ("evolution.age_min_reproduction", e.age_min_reproduction),
        ("evolution.cout_reproduction", e.cout_reproduction),
        (
            "evolution.reserve_apres_naissance",
            e.reserve_apres_naissance,
        ),
        ("evolution.ecart_type_poids", e.ecart_type_poids),
        ("evolution.poids_remplacement_max", e.poids_remplacement_max),
        ("evolution.ecart_type_biais", e.ecart_type_biais),
        (
            "evolution.poids_nouveau_cable_max",
            e.poids_nouveau_cable_max,
        ),
        ("evolution.ecart_type_corps", e.ecart_type_corps),
        ("evolution.cout_neurone", e.cout_neurone),
        ("evolution.cout_cable", e.cout_cable),
        (
            "evolution.plancher_predateurs_jusqu_a",
            e.plancher_predateurs_jusqu_a,
        ),
    ] {
        if !valeur.is_finite() || valeur < 0.0 {
            problemes.push(format!(
                "{nom} doit être un nombre positif ou nul (valeur actuelle : {valeur})"
            ));
        }
    }
    if e.population_min > e.population_max {
        problemes.push(format!(
            "evolution.population_min ({}) ne peut pas dépasser evolution.population_max ({})",
            e.population_min, e.population_max
        ));
    }
    if !e.actif {
        return;
    }
    use crate::genome as g;
    for (nom, valeur, min, max) in [
        ("creatures.rayon", c.rayon, g::RAYON_MIN, g::RAYON_MAX),
        (
            "creatures.angle_oeil",
            c.angle_oeil,
            g::ANGLE_OEIL_MIN,
            g::ANGLE_OEIL_MAX,
        ),
        (
            "creatures.demi_angle_oeil",
            c.demi_angle_oeil,
            g::DEMI_ANGLE_MIN,
            g::DEMI_ANGLE_MAX,
        ),
        (
            "creatures.portee_oeil",
            c.portee_oeil,
            g::PORTEE_MIN,
            g::PORTEE_MAX,
        ),
    ] {
        if !(min..=max).contains(&valeur) {
            problemes.push(format!(
                "{nom} doit rester dans les bornes du génome quand l'évolution est active : \
                 entre {min} et {max} (valeur actuelle : {valeur})"
            ));
        }
    }
}

/// Ajoute un problème si `valeur` n'est pas un nombre strictement positif.
fn strictement_positif_dans(problemes: &mut Vec<String>, nom: &str, valeur: f32) {
    if !valeur.is_finite() || valeur <= 0.0 {
        problemes.push(format!(
            "{nom} doit être un nombre strictement positif (valeur actuelle : {valeur})"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_creatures_invalides_sont_refusees_avec_un_message_clair() {
        let config = ConfigMonde {
            creatures: ConfigCreatures {
                rayon: 0.0,
                energie_max: 10.0, // < energie_initiale (50)
                demi_angle_oeil: 4.0,
                ..ConfigCreatures::default()
            },
            ..ConfigMonde::default()
        };
        let erreur = config.valider().unwrap_err();
        assert_eq!(erreur.problemes.len(), 3, "{erreur}");
        assert!(erreur.to_string().contains("creatures.rayon"));
        assert!(erreur.to_string().contains("creatures.energie_max"));
        assert!(erreur.to_string().contains("creatures.demi_angle_oeil"));
    }

    #[test]
    fn le_cerveau_se_lit_depuis_un_texte() {
        assert_eq!("hasard".parse(), Ok(TypeCerveau::Hasard));
        assert_eq!("immobile".parse(), Ok(TypeCerveau::Immobile));
        let erreur = "genial".parse::<TypeCerveau>().unwrap_err();
        assert!(erreur.contains("cerveau inconnu"));
    }

    #[test]
    fn le_pas_de_temps_par_defaut_vaut_un_trentieme() {
        assert!((ConfigMonde::default().pas_de_temps - 1.0 / 30.0).abs() < 1e-6);
    }

    #[test]
    fn la_configuration_par_defaut_est_valide() {
        assert_eq!(ConfigMonde::default().valider(), Ok(()));
    }

    #[test]
    fn l_evolution_est_inactive_par_defaut_et_ses_valeurs_sont_valides() {
        let mut config = ConfigMonde::default();
        assert!(!config.evolution.actif);
        config.evolution.actif = true;
        assert_eq!(config.valider(), Ok(()));
    }

    #[test]
    fn la_predation_est_inactive_par_defaut_et_se_valide() {
        let config = ConfigMonde::default();
        assert!(!config.predation.actif);
        assert_eq!(config.predation.nombre_canaux(), 1);
        let mut actif = config.clone();
        actif.predation.actif = true;
        assert_eq!(actif.predation.nombre_canaux(), 3);
        assert_eq!(actif.valider(), Ok(()));

        let config = ConfigMonde {
            predation: ConfigPredation {
                rendement_predation: 1.5,
                cout_machoire: -1.0,
                rapport_taille_max: 0.0,
                ..ConfigPredation::default()
            },
            ..ConfigMonde::default()
        };
        let texte = config.valider().unwrap_err().to_string();
        for attendu in [
            "predation.rendement_predation",
            "predation.cout_machoire",
            "predation.rapport_taille_max",
        ] {
            assert!(texte.contains(attendu), "{attendu} absent de : {texte}");
        }
    }

    #[test]
    fn une_evolution_invalide_est_refusee_avec_un_message_clair() {
        let config = ConfigMonde {
            creatures: ConfigCreatures {
                portee_oeil: 60.0, // hors des bornes du génome (5 à 50)
                ..ConfigCreatures::default()
            },
            evolution: ConfigEvolution {
                actif: true,
                proba_ajouter_cable: 1.5,
                cout_cable: -1.0,
                population_min: 500,
                ..ConfigEvolution::default()
            },
            ..ConfigMonde::default()
        };
        let erreur = config.valider().unwrap_err();
        assert_eq!(erreur.problemes.len(), 4, "{erreur}");
        let texte = erreur.to_string();
        for attendu in [
            "evolution.proba_ajouter_cable",
            "evolution.cout_cable",
            "evolution.population_min",
            "creatures.portee_oeil",
        ] {
            assert!(texte.contains(attendu), "{attendu} absent de : {texte}");
        }
    }

    #[test]
    fn une_largeur_negative_est_refusee_avec_un_message_clair() {
        let config = ConfigMonde {
            largeur: -10.0,
            ..ConfigMonde::default()
        };
        let erreur = config.valider().unwrap_err();
        assert_eq!(erreur.problemes.len(), 1);
        assert!(erreur.problemes[0].contains("largeur"));
        assert!(erreur.problemes[0].contains("strictement positif"));
    }

    #[test]
    fn un_gradient_hors_de_zero_un_est_refuse() {
        for valeur in [-0.1, 1.0, 1.5, f32::NAN] {
            let config = ConfigMonde {
                gradient_nord_sud: valeur,
                ..ConfigMonde::default()
            };
            let erreur = config.valider().unwrap_err();
            assert_eq!(erreur.problemes.len(), 1, "{erreur}");
            assert!(erreur.problemes[0].contains("gradient_nord_sud"));
        }
        for valeur in [0.0, 0.5, 0.99] {
            let config = ConfigMonde {
                gradient_nord_sud: valeur,
                ..ConfigMonde::default()
            };
            assert!(config.valider().is_ok(), "{valeur}");
        }
    }

    #[test]
    fn tous_les_problemes_sont_signales_d_un_coup() {
        let config = ConfigMonde {
            pas_de_temps: 0.0,
            energie_par_granule: f32::NAN,
            restitution_murs: 1.5,
            ..ConfigMonde::default()
        };
        let erreur = config.valider().unwrap_err();
        assert_eq!(erreur.problemes.len(), 3, "{erreur}");
    }

    #[test]
    fn un_monde_trop_petit_est_refuse() {
        let config = ConfigMonde {
            largeur: 1.5,
            ..ConfigMonde::default()
        };
        assert!(config.valider().unwrap_err().problemes[0].contains("trop petit"));
    }

    #[test]
    fn la_croissance_va_de_la_fraction_de_naissance_a_un_en_ligne_droite() {
        let c = ConfigCroissance {
            fraction_naissance: 0.5,
            duree: 30.0,
            ..ConfigCroissance::default()
        };
        assert!(c.active());
        assert_eq!(c.facteur(0.0), 0.5);
        assert_eq!(c.facteur(15.0), 0.75);
        assert_eq!(c.facteur(30.0), 1.0);
        assert_eq!(c.facteur(1000.0), 1.0);
        // Par défaut : adulte dès la naissance.
        let defaut = ConfigCroissance::default();
        assert!(!defaut.active());
        assert_eq!(defaut.facteur(0.0), 1.0);
    }

    #[test]
    fn une_croissance_mal_formee_est_refusee() {
        let refus = |fraction_naissance: f32, duree: f32| {
            let config = ConfigMonde {
                croissance: ConfigCroissance {
                    fraction_naissance,
                    duree,
                    ..ConfigCroissance::default()
                },
                ..ConfigMonde::default()
            };
            config.valider().err().map(|e| e.to_string())
        };
        assert!(refus(0.0, 30.0).unwrap().contains("fraction_naissance"));
        assert!(refus(1.2, 30.0).unwrap().contains("fraction_naissance"));
        assert!(
            refus(f32::NAN, 30.0)
                .unwrap()
                .contains("fraction_naissance")
        );
        assert!(refus(0.5, -1.0).unwrap().contains("croissance.duree"));
        assert!(refus(0.5, 0.0).unwrap().contains("strictement positive"));
        // Acceptés : la règle d'avant, et les valeurs de la démo.
        assert_eq!(refus(1.0, 0.0), None);
        assert_eq!(refus(0.5, 30.0), None);
    }

    #[test]
    fn peut_mordre_suit_le_rapport_des_tailles_et_la_lignee() {
        use crate::genome::Classe;
        let mut p = ConfigPredation::default();
        assert!(!p.epargner_sa_lignee, "règle absente par défaut");
        assert!(!p.epargner_sa_lignee_meme_classe);
        // Rapport 0,8 : 1,2 se mord par 1,5, pas 1,3.
        assert!(p.peut_mordre(1.5, 1, Classe::Carnivore, 1.2, 2, Classe::Herbivore));
        assert!(!p.peut_mordre(1.5, 1, Classe::Carnivore, 1.3, 2, Classe::Herbivore));
        // Sans la règle, la lignée ne compte pas.
        assert!(p.peut_mordre(1.5, 1, Classe::Carnivore, 1.0, 1, Classe::Carnivore));
        p.epargner_sa_lignee = true;
        assert!(
            !p.peut_mordre(1.5, 1, Classe::Carnivore, 1.0, 1, Classe::Carnivore),
            "même lignée : épargnée"
        );
        assert!(
            !p.peut_mordre(1.5, 1, Classe::Carnivore, 1.0, 1, Classe::Herbivore),
            "règle large : même lignée épargnée quelle que soit la classe"
        );
        assert!(
            p.peut_mordre(1.5, 1, Classe::Carnivore, 1.0, 2, Classe::Herbivore),
            "autre lignée : mordue"
        );
        assert!(
            !p.peut_mordre(1.5, 1, Classe::Carnivore, 1.3, 2, Classe::Herbivore),
            "trop grosse, toujours"
        );
        // Variante même classe : épargne les carnivores de sa lignée, mais mord
        // les herbivores même s'ils descendent de la même lignée.
        p.epargner_sa_lignee_meme_classe = true;
        assert!(
            !p.peut_mordre(1.5, 1, Classe::Carnivore, 1.0, 1, Classe::Carnivore),
            "même lignée et même classe : épargnée"
        );
        assert!(
            p.peut_mordre(1.5, 1, Classe::Carnivore, 1.0, 1, Classe::Herbivore),
            "même lignée mais classe différente : mordue"
        );
    }

    #[test]
    fn le_vieillissement_augmente_le_metabolisme_et_reduit_la_force() {
        let v = ConfigVieillissement {
            debut: 180.0,
            periode_metabolisme: 120.0,
            duree_affaiblissement: 240.0,
            force_min: 0.3,
            selon_taille: false,
        };
        assert!(v.actif());
        assert_eq!(v.facteur_metabolisme(0.0, 1.0), 1.0);
        assert_eq!(v.facteur_metabolisme(180.0, 1.0), 1.0);
        assert!((v.facteur_metabolisme(300.0, 1.0) - 2.0).abs() < 1e-6);
        assert!((v.facteur_metabolisme(420.0, 1.0) - 3.0).abs() < 1e-6);
        assert_eq!(v.facteur_force(180.0, 1.0), 1.0);
        assert!((v.facteur_force(300.0, 1.0) - 0.65).abs() < 1e-6);
        assert!((v.facteur_force(420.0, 1.0) - 0.3).abs() < 1e-6);
        assert!((v.facteur_force(600.0, 1.0) - 0.3).abs() < 1e-6);

        // Avec `selon_taille`, un gros corps (rayon 1,5) ne commence à vieillir
        // qu'à 180 × 1,5² = 405 s, alors qu'un petit (rayon 1,0) commence à 180 s.
        let v_taille = ConfigVieillissement {
            selon_taille: true,
            ..v
        };
        assert!((v_taille.debut_effectif(1.0) - 180.0).abs() < 1e-6);
        assert!((v_taille.debut_effectif(1.5) - 405.0).abs() < 1e-6);
        assert_eq!(v_taille.facteur_metabolisme(300.0, 1.5), 1.0);
        assert!(v_taille.facteur_metabolisme(300.0, 1.0) > 1.5);

        let defaut = ConfigVieillissement::default();
        assert!(!defaut.actif());
        assert_eq!(defaut.facteur_metabolisme(1000.0, 1.0), 1.0);
        assert_eq!(defaut.facteur_force(1000.0, 1.0), 1.0);
    }

    #[test]
    fn carcasse_viande_pure_et_specialisation_digestive_penalisent_les_omnivores() {
        let p = ConfigPredation {
            rendement_predation: 0.9,
            carcasse_viande_pure: true,
            specialisation_digestive: true,
            ..ConfigPredation::default()
        };
        // Herbivore pur (0) : 100 % plantes, 0 % viande et 0 % carcasse.
        assert!((p.rendement_granule(0.0, false) - 1.0).abs() < 1e-6);
        assert_eq!(p.rendement_granule(0.0, true), 0.0);
        assert_eq!(p.rendement_viande(0.0), 0.0);
        // Carnivore pur (1) : 0 % plantes, 90 % viande et 90 % carcasse.
        assert_eq!(p.rendement_granule(1.0, false), 0.0);
        assert!((p.rendement_granule(1.0, true) - 0.9).abs() < 1e-6);
        assert!((p.rendement_viande(1.0) - 0.9).abs() < 1e-6);
        // Omnivore (0,5) : 25 % plantes, 22,5 % viande/carcasse.
        assert!((p.rendement_granule(0.5, false) - 0.25).abs() < 1e-6);
        assert!((p.rendement_granule(0.5, true) - 0.225).abs() < 1e-6);
    }

    #[test]
    fn valide_les_parametres_ctrnn_equilibres() {
        let mut c = ConfigMonde::default();
        c.vie_interieure.proba_cable_recurrent = 1.5;
        c.vie_interieure.poids_initial_recurrent_max = -0.1;
        let err = c.valider().unwrap_err();
        assert!(
            err.problemes
                .iter()
                .any(|m| m.contains("proba_cable_recurrent"))
        );
        assert!(
            err.problemes
                .iter()
                .any(|m| m.contains("poids_initial_recurrent_max"))
        );
    }
}
