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
    /// Fourrés (sections `[[fourres]]`, étape 5c, deuxième passage) :
    /// enclos à passages étroits, refuges des petites proies. Vide par
    /// défaut : aucun obstacle, comme avant.
    pub fourres: Vec<Fourre>,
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
    /// Une créature de rayon `rayon_mordeur` et de lignée `lignee_mordeur`
    /// peut-elle mordre une créature de rayon `rayon_victime` et de lignée
    /// `lignee_victime` ? Oui si la victime n'est pas plus grosse que
    /// `rayon_mordeur × rapport_taille_max` et, quand `epargner_sa_lignee`
    /// est vrai, si elle n'est pas de la même lignée. La mâchoire et la
    /// distance se vérifient à part. Sert à la morsure, aux canaux
    /// « petite créature » et « danger » et au relevé des proies à portée.
    pub fn peut_mordre(
        &self,
        rayon_mordeur: f32,
        lignee_mordeur: Identifiant,
        rayon_victime: f32,
        lignee_victime: Identifiant,
    ) -> bool {
        rayon_victime <= rayon_mordeur * self.rapport_taille_max
            && !(self.epargner_sa_lignee && lignee_mordeur == lignee_victime)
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
}

impl Default for ConfigCroissance {
    fn default() -> Self {
        Self {
            fraction_naissance: 1.0,
            duree: 0.0,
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
            fourres: Vec::new(),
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
                portee_oeil: 30.0, // hors des bornes du génome (5 à 25)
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
        let mut p = ConfigPredation::default();
        assert!(!p.epargner_sa_lignee, "règle absente par défaut");
        // Rapport 0,8 : 1,2 se mord par 1,5, pas 1,3.
        assert!(p.peut_mordre(1.5, 1, 1.2, 2));
        assert!(!p.peut_mordre(1.5, 1, 1.3, 2));
        // Sans la règle, la lignée ne compte pas.
        assert!(p.peut_mordre(1.5, 1, 1.0, 1));
        p.epargner_sa_lignee = true;
        assert!(!p.peut_mordre(1.5, 1, 1.0, 1), "même lignée : épargnée");
        assert!(p.peut_mordre(1.5, 1, 1.0, 2), "autre lignée : mordue");
        assert!(!p.peut_mordre(1.5, 1, 1.3, 2), "trop grosse, toujours");
    }
}
