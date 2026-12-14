//! Archipel et continent `2 × 2` (étape 6) : plusieurs îlots reliés par des
//! frontières locales (*Stepping-Stone*) et des files d'attente abstraites.
//!
//! La topologie est décrite par arêtes orientées entre bords (`Nord`, `Sud`,
//! `Est`, `Ouest`) : elle couvre aussi bien un continent `2 × 2` plat en V1
//! qu'une planète complète *Cubed Sphere* à 6 faces à l'étape 9.
//!
//! Conservation de l'énergie : lors des migrations naturelles, chaque migrant
//! emporte son énergie (`energie + energie_corps`), de sorte que la somme des
//! énergies de tous les îlots et de toutes les files d'attente reste égale au
//! budget total du continent, au millième près.

use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI};

use serde::{Deserialize, Serialize};

use crate::config::ConfigMonde;
use crate::empreinte::Empreinte;
use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::export::CreatureExportee;
use crate::genome::Genome;
use crate::geometrie::Vec2;
use crate::monde::Monde;

/// L'un des quatre bords d'un îlot carré ou rectangulaire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bord {
    Nord,
    Sud,
    Est,
    Ouest,
}

impl Bord {
    /// Bord opposé sur un voisin aligné (ex. Est ↔ Ouest, Nord ↔ Sud).
    pub fn oppose(self) -> Self {
        match self {
            Bord::Nord => Bord::Sud,
            Bord::Sud => Bord::Nord,
            Bord::Est => Bord::Ouest,
            Bord::Ouest => Bord::Est,
        }
    }

    /// Position d'entrée juste à l'intérieur d'un îlot de taille
    /// `largeur × hauteur` sur ce bord, à la coordonnée normalisée `t` dans
    /// `[0 ; 1]`.
    pub fn position_entree(self, t: f32, rayon: f32, largeur: f32, hauteur: f32) -> Vec2 {
        let marge = rayon + 1.0;
        let t = t.clamp(0.0, 1.0);
        let x_libre = (marge + t * (largeur - 2.0 * marge).max(0.0)).clamp(marge, largeur - marge);
        let y_libre = (marge + t * (hauteur - 2.0 * marge).max(0.0)).clamp(marge, hauteur - marge);
        match self {
            Bord::Nord => Vec2::new(x_libre, hauteur - marge),
            Bord::Sud => Vec2::new(x_libre, marge),
            Bord::Est => Vec2::new(largeur - marge, y_libre),
            Bord::Ouest => Vec2::new(marge, y_libre),
        }
    }

    /// Orientation pointant droit vers l'intérieur depuis ce bord.
    pub fn orientation_interieure(self) -> f32 {
        match self {
            Bord::Nord => -FRAC_PI_2,
            Bord::Sud => FRAC_PI_2,
            Bord::Est => PI,
            Bord::Ouest => 0.0,
        }
    }
}

/// Mode d'ouverture d'une frontière entre deux îlots adjacents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ModeFrontiere {
    /// Bordure ouverte sur toute la longueur `[0 ; 1]` (flux intra-continental).
    /// `debit_max = 0` signifie illimité. Si `periode_debit > 0`, `debit_max`
    /// s'applique par fenêtre de `periode_debit` secondes simulées ; sinon par
    /// tranche de synchronisation.
    Ouverte {
        #[serde(default)]
        debit_max: u32,
        #[serde(default)]
        periode_debit: f32,
    },
    /// Passage localisé à ouverture cyclique (pont de glace, col saisonnier,
    /// banc de sable) : segment `[centre - demi_largeur ; centre + demi_largeur]`
    /// ouvert quand `((temps + phase) % periode) < duree_ouverture`.
    PassageCyclique {
        #[serde(default = "centre_defaut")]
        centre: f32,
        #[serde(default = "demi_largeur_defaut")]
        demi_largeur: f32,
        /// Période complète du cycle, en secondes simulées.
        periode: f32,
        /// Durée d'ouverture au sein de chaque période, en secondes simulées.
        duree_ouverture: f32,
        /// Décalage de phase, en secondes simulées (0 par défaut).
        #[serde(default)]
        phase: f32,
        /// Nombre maximal de passages par cycle d'ouverture (0 = illimité).
        #[serde(default)]
        debit_max: u32,
    },
}

fn centre_defaut() -> f32 {
    0.5
}

fn demi_largeur_defaut() -> f32 {
    0.15
}

impl ModeFrontiere {
    /// Vérifie si le passage est ouvert au temps simulé `temps_s`, et renvoie
    /// le segment actif `[t_min, t_max]` ainsi que l'indice du cycle courant.
    pub fn fenetre_ouverte(&self, temps_s: f64) -> Option<(f32, f32, u64)> {
        match *self {
            ModeFrontiere::Ouverte { periode_debit, .. } => {
                let cycle = if periode_debit > 0.0 {
                    (temps_s / f64::from(periode_debit)).floor() as u64
                } else {
                    0
                };
                Some((0.0, 1.0, cycle))
            }
            ModeFrontiere::PassageCyclique {
                centre,
                demi_largeur,
                periode,
                duree_ouverture,
                phase,
                ..
            } => {
                if periode <= 0.0 || duree_ouverture <= 0.0 {
                    return None;
                }
                let t = temps_s + f64::from(phase);
                let cycle = (t / f64::from(periode)).floor() as u64;
                let dans_cycle = t.rem_euclid(f64::from(periode));
                if dans_cycle < f64::from(duree_ouverture) {
                    Some((
                        (centre - demi_largeur).clamp(0.0, 1.0),
                        (centre + demi_largeur).clamp(0.0, 1.0),
                        cycle,
                    ))
                } else {
                    None
                }
            }
        }
    }

    pub fn debit_max(&self) -> u32 {
        match *self {
            ModeFrontiere::Ouverte { debit_max, .. }
            | ModeFrontiere::PassageCyclique { debit_max, .. } => debit_max,
        }
    }
}

/// Description déclarative d'un lien de frontière depuis un îlot vers un autre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigLienFrontiere {
    pub bord_depart: Bord,
    /// Nom de l'îlot voisin destinataire.
    pub vers: String,
    /// Bord d'arrivée sur l'îlot destinataire (par défaut : l'opposé de
    /// `bord_depart`).
    #[serde(default)]
    pub bord_arrivee: Option<Bord>,
    /// Inverse la coordonnée `t → 1 − t` le long du bord (prévu pour les
    /// jonctions tournées de la future *Cubed Sphere*).
    #[serde(default)]
    pub inverser: bool,
    pub mode: ModeFrontiere,
}

/// Configuration d'un îlot dans un archipel.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigIlot {
    pub nom: String,
    pub config: ConfigMonde,
    pub liens: Vec<ConfigLienFrontiere>,
}

/// Configuration complète d'un archipel local.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigArchipel {
    /// Nombre de pas simulés entre deux synchronisations de migrations
    /// (défaut : 30 pas = 1 s simulée).
    pub pas_synchronisation: u32,
    /// Délai individuel anti ping-pong après une migration, en secondes
    /// simulées (défaut : 30 s).
    pub cooldown_migration: f32,
    /// Fraction par seconde simulée de l'écart énergétique (`energie_ilot -
    /// budget_nominal`) rééquilibrée doucement entre les `reservoir`s libres
    /// du continent (0 = désactivé, ex. 0,005 = 0,5 %/s). Empêche un îlot
    /// pauvre de vider le réservoir d'un voisin riche par diffusion nette,
    /// tout en conservant l'énergie totale du continent au millième près.
    pub taux_reequilibrage_reservoir: f32,
    pub ilots: Vec<ConfigIlot>,
}

/// Règle interne passée à `Monde::extraire_migrants` pour un bord actif.
pub(crate) struct RegleSortie {
    pub rang_lien: usize,
    pub bord: Bord,
    pub t_min: f32,
    pub t_max: f32,
    pub debit_restant: u32,
}

/// Migrant fraîchement extrait d'un îlot avant mise en file d'attente.
pub(crate) struct MigrantExtrait {
    pub rang_lien: usize,
    pub t: f32,
    pub migrant: CreatureExportee,
}

/// Un migrant en transit dans la file d'attente abstraite vers son îlot cible.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassageEnAttente {
    pub migrant: CreatureExportee,
    pub bord_arrivee: Bord,
    pub position_bord: f32,
    pub depuis_ilot: usize,
}

/// File d'attente abstraite en mémoire entre îlots (prépare le transport
/// réseau asynchrone de l'étape 9 sans couplage).
#[derive(Debug, Clone, Default)]
pub struct FilePassage {
    elements: VecDeque<PassageEnAttente>,
}

impl FilePassage {
    pub fn pousser(&mut self, passage: PassageEnAttente) {
        self.elements.push_back(passage);
    }

    pub fn retirer(&mut self) -> Option<PassageEnAttente> {
        self.elements.pop_front()
    }

    pub fn replacer_en_tete(&mut self, passage: PassageEnAttente) {
        self.elements.push_front(passage);
    }

    pub fn len(&self) -> usize {
        self.elements.len()
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    /// Somme exacte des énergies des migrants actuellement dans la file.
    pub fn energie_totale(&self) -> Energie {
        self.elements
            .iter()
            .map(|p| p.migrant.energie_totale())
            .sum()
    }
}

/// Lien résolu entre deux îlots, avec son suivi de débit par cycle.
#[derive(Debug, Clone)]
pub struct LienResolu {
    pub bord_depart: Bord,
    pub vers_ilot: usize,
    pub bord_arrivee: Bord,
    pub inverser: bool,
    pub mode: ModeFrontiere,
    /// Cycle d'ouverture en cours (pour réinitialiser `passages_dans_cycle`).
    dernier_cycle: Option<u64>,
    passages_dans_cycle: u32,
}

/// Événement de migration livré pour journalisation / statistiques.
#[derive(Debug, Clone, PartialEq)]
pub struct EvenementMigration {
    pub temps_s: f64,
    pub depuis_ilot: String,
    pub vers_ilot: String,
    pub classe: crate::genome::Classe,
    pub rayon: f32,
    pub generation: u32,
    pub code_ilot_origine: u16,
}

/// Un îlot vivant dans un [`Archipel`].
#[derive(Debug, Clone)]
pub struct Ilot {
    pub nom: String,
    pub code: u16,
    pub budget_nominal: Energie,
    pub monde: Monde,
    pub liens: Vec<LienResolu>,
    pub migrations_sortantes: u64,
    pub migrations_entrantes: u64,
}

/// Un continent / archipel composé de plusieurs îlots reliés par des files de
/// passage abstraites.
#[derive(Debug, Clone)]
pub struct Archipel {
    pub ilots: Vec<Ilot>,
    pub files: Vec<FilePassage>,
    pub pas_synchronisation: u32,
    pub cooldown_migration: f32,
    pub taux_reequilibrage_reservoir: f32,
    pas_depuis_synchro: u32,
    budget_total: Energie,
}

impl Archipel {
    /// Construit un archipel, valide sa topologie (tous les noms de voisins
    /// existent, pas de boucle vers soi-même, paramètres positifs) et
    /// initialise chaque îlot avec sa population éventuelle.
    pub fn nouveau(
        config: ConfigArchipel,
        populations: Option<Vec<Vec<(Genome, u32)>>>,
    ) -> Result<Self, String> {
        if config.ilots.is_empty() {
            return Err("un archipel doit contenir au moins un îlot".to_string());
        }
        if config.pas_synchronisation == 0 {
            return Err("pas_synchronisation doit être strictement positif".to_string());
        }
        if !config.cooldown_migration.is_finite() || config.cooldown_migration < 0.0 {
            return Err("cooldown_migration doit être positif ou nul".to_string());
        }
        if !config.taux_reequilibrage_reservoir.is_finite()
            || !(0.0..=1.0).contains(&config.taux_reequilibrage_reservoir)
        {
            return Err("taux_reequilibrage_reservoir doit être compris entre 0 et 1".to_string());
        }
        if let Some(ref pops) = populations
            && pops.len() != config.ilots.len()
        {
            return Err(format!(
                "nombre de populations ({}) différent du nombre d'îlots ({})",
                pops.len(),
                config.ilots.len()
            ));
        }

        // Vérifier l'unicité des noms et construire la table nom → rang.
        let mut noms: Vec<String> = Vec::with_capacity(config.ilots.len());
        for ilot in &config.ilots {
            if ilot.nom.trim().is_empty() {
                return Err("chaque îlot doit porter un nom non vide".to_string());
            }
            if noms.contains(&ilot.nom) {
                return Err(format!("nom d'îlot en double : {}", ilot.nom));
            }
            noms.push(ilot.nom.clone());
        }

        let mut ilots = Vec::with_capacity(config.ilots.len());
        let mut budget_total = Energie::ZERO;

        for (rang, cfg_ilot) in config.ilots.into_iter().enumerate() {
            let mut liens = Vec::with_capacity(cfg_ilot.liens.len());
            for lien in cfg_ilot.liens {
                let Some(vers_ilot) = noms.iter().position(|n| n == &lien.vers) else {
                    return Err(format!(
                        "îlot '{}' : lien vers un îlot inconnu '{}'",
                        cfg_ilot.nom, lien.vers
                    ));
                };
                if vers_ilot == rang {
                    return Err(format!(
                        "îlot '{}' : un lien ne peut pas pointer vers le même îlot",
                        cfg_ilot.nom
                    ));
                }
                if let ModeFrontiere::PassageCyclique {
                    periode,
                    duree_ouverture,
                    ..
                } = lien.mode
                    && (periode <= 0.0 || duree_ouverture < 0.0 || duree_ouverture > periode)
                {
                    return Err(format!(
                        "îlot '{}' : passage cyclique invalide (periode={periode}, duree_ouverture={duree_ouverture})",
                        cfg_ilot.nom
                    ));
                }
                liens.push(LienResolu {
                    bord_depart: lien.bord_depart,
                    vers_ilot,
                    bord_arrivee: lien
                        .bord_arrivee
                        .unwrap_or_else(|| lien.bord_depart.oppose()),
                    inverser: lien.inverser,
                    mode: lien.mode,
                    dernier_cycle: None,
                    passages_dans_cycle: 0,
                });
            }

            let budget_ilot = Energie::depuis_unites(cfg_ilot.config.energie_totale_max);
            let mut monde = match populations.as_ref().and_then(|p| p.get(rang)) {
                Some(pop) if !pop.is_empty() => {
                    Monde::nouveau_avec_population(cfg_ilot.config, pop.clone())
                        .map_err(|e| format!("îlot '{}' invalide : {e}", cfg_ilot.nom))?
                        .0
                }
                _ => Monde::nouveau(cfg_ilot.config)
                    .map_err(|e| format!("îlot '{}' invalide : {e}", cfg_ilot.nom))?,
            };
            let code = (rang + 1) as u16;
            monde.definir_ilot_origine_tous(code);
            budget_total += budget_ilot;
            ilots.push(Ilot {
                nom: cfg_ilot.nom,
                code,
                budget_nominal: budget_ilot,
                monde,
                liens,
                migrations_sortantes: 0,
                migrations_entrantes: 0,
            });
        }

        let files = vec![FilePassage::default(); ilots.len()];
        Ok(Self {
            ilots,
            files,
            pas_synchronisation: config.pas_synchronisation,
            cooldown_migration: config.cooldown_migration,
            taux_reequilibrage_reservoir: config.taux_reequilibrage_reservoir,
            pas_depuis_synchro: 0,
            budget_total,
        })
    }

    /// Budget total d'énergie du continent (somme des `energie_totale_max`).
    pub fn budget_energie_exact(&self) -> Energie {
        self.budget_total
    }

    /// Énergie totale exacte actuellement dans le continent (tous les îlots +
    /// toutes les files d'attente en transit). Doit toujours égaler
    /// `budget_energie_exact()`.
    pub fn energie_totale_exacte(&self) -> Energie {
        let dans_ilots: Energie = self
            .ilots
            .iter()
            .map(|i| i.monde.energie_totale_exacte())
            .sum();
        let dans_files: Energie = self.files.iter().map(|f| f.energie_totale()).sum();
        dans_ilots + dans_files
    }

    /// Fait avancer tous les îlots d'une tranche de `pas_synchronisation` pas
    /// en séquentiel, puis synchronise les migrations entre îlots.
    pub fn avancer_tranche(&mut self) -> Vec<EvenementMigration> {
        let n = self.pas_synchronisation;
        self.avancer_tranche_avec(|ilots| {
            for ilot in ilots.iter_mut() {
                for _ in 0..n {
                    ilot.monde.pas();
                }
            }
        })
    }

    /// Variante permettant à l'appelant (ex. `genofauna-lab` avec `rayon`) de
    /// faire tourner les îlots en parallèle sur la tranche, tout en gardant la
    /// synchronisation des migrations 100 % déterministe.
    pub fn avancer_tranche_avec(
        &mut self,
        executer: impl FnOnce(&mut [Ilot]),
    ) -> Vec<EvenementMigration> {
        executer(&mut self.ilots);
        self.pas_depuis_synchro = 0;
        self.synchroniser_migrations()
    }

    /// Fait avancer tous les îlots d'un nombre arbitraire de pas `nb_pas` (ex.
    /// 1 pas/image en temps réel dans Unity, ou 30–50 pas/image en accéléré),
    /// en synchronisant les migrations exactement tous les `pas_synchronisation`
    /// pas. Donne strictement la même empreinte bit à bit que `avancer_tranche`.
    pub fn avancer_pas_avec(
        &mut self,
        nb_pas: u32,
        mut executer: impl FnMut(&mut [Ilot], u32),
    ) -> Vec<EvenementMigration> {
        let mut restant = nb_pas;
        let mut evenements = Vec::new();
        while restant > 0 {
            let jusqu_a_synchro = self
                .pas_synchronisation
                .saturating_sub(self.pas_depuis_synchro)
                .max(1);
            let bloc = restant.min(jusqu_a_synchro);
            executer(&mut self.ilots, bloc);
            self.pas_depuis_synchro += bloc;
            restant -= bloc;
            if self.pas_depuis_synchro >= self.pas_synchronisation {
                self.pas_depuis_synchro = 0;
                evenements.extend(self.synchroniser_migrations());
            }
        }
        evenements
    }

    /// Synchronise les migrations dans l'ordre déterministe des îlots (`0..N`) :
    /// 1. extrait les migrants aux bords ouverts / passages cycliques actifs
    ///    et les place dans les files d'attente destinataires ;
    /// 2. fait entrer les migrants en attente dans chaque îlot destinataire.
    pub fn synchroniser_migrations(&mut self) -> Vec<EvenementMigration> {
        let noms: Vec<String> = self.ilots.iter().map(|i| i.nom.clone()).collect();
        let mut evenements = Vec::new();

        // Phase 1 : extraction des migrants dans les files d'attente.
        for rang_ilot in 0..self.ilots.len() {
            let ilot = &mut self.ilots[rang_ilot];
            let dt = ilot.monde.config().pas_de_temps;
            let temps_s = ilot.monde.temps_simule();
            let cooldown_pas = (f64::from(self.cooldown_migration) / f64::from(dt)).ceil() as u32;

            let mut regles = Vec::new();
            for (rang_lien, lien) in ilot.liens.iter_mut().enumerate() {
                let Some((t_min, t_max, cycle)) = lien.mode.fenetre_ouverte(temps_s) else {
                    continue;
                };
                match lien.mode {
                    ModeFrontiere::PassageCyclique { debit_max, .. } => {
                        if lien.dernier_cycle != Some(cycle) {
                            lien.dernier_cycle = Some(cycle);
                            lien.passages_dans_cycle = 0;
                        }
                        let debit_restant = if debit_max == 0 {
                            u32::MAX
                        } else {
                            debit_max.saturating_sub(lien.passages_dans_cycle)
                        };
                        if debit_restant > 0 {
                            regles.push(RegleSortie {
                                rang_lien,
                                bord: lien.bord_depart,
                                t_min,
                                t_max,
                                debit_restant,
                            });
                        }
                    }
                    ModeFrontiere::Ouverte {
                        debit_max,
                        periode_debit,
                    } => {
                        let debit_restant = if debit_max == 0 {
                            u32::MAX
                        } else if periode_debit > 0.0 {
                            if lien.dernier_cycle != Some(cycle) {
                                lien.dernier_cycle = Some(cycle);
                                lien.passages_dans_cycle = 0;
                            }
                            debit_max.saturating_sub(lien.passages_dans_cycle)
                        } else {
                            debit_max
                        };
                        if debit_restant > 0 {
                            regles.push(RegleSortie {
                                rang_lien,
                                bord: lien.bord_depart,
                                t_min,
                                t_max,
                                debit_restant,
                            });
                        }
                    }
                }
            }

            if regles.is_empty() {
                continue;
            }
            let extraits =
                ilot.monde
                    .extraire_migrants(&noms[rang_ilot], &mut regles, cooldown_pas);
            for ext in extraits {
                let lien = &mut ilot.liens[ext.rang_lien];
                let suivi_cycle = match lien.mode {
                    ModeFrontiere::PassageCyclique { .. } => true,
                    ModeFrontiere::Ouverte { periode_debit, .. } => periode_debit > 0.0,
                };
                if suivi_cycle {
                    lien.passages_dans_cycle = lien.passages_dans_cycle.saturating_add(1);
                }
                let t_arrivee = if lien.inverser { 1.0 - ext.t } else { ext.t };
                let vers = lien.vers_ilot;
                let bord_arrivee = lien.bord_arrivee;
                ilot.migrations_sortantes += 1;
                self.files[vers].pousser(PassageEnAttente {
                    migrant: ext.migrant,
                    bord_arrivee,
                    position_bord: t_arrivee,
                    depuis_ilot: rang_ilot,
                });
            }
        }

        // Phase 2 : accueil des migrants en file d'attente dans chaque îlot.
        for rang_dest in 0..self.ilots.len() {
            let ilot = &mut self.ilots[rang_dest];
            let largeur = ilot.monde.config().largeur;
            let hauteur = ilot.monde.config().hauteur;
            let temps_s = ilot.monde.temps_simule();

            let a_traiter = self.files[rang_dest].len();
            for _ in 0..a_traiter {
                let Some(passage) = self.files[rang_dest].retirer() else {
                    break;
                };
                let rayon = passage.migrant.genome.rayon;
                let position = passage.bord_arrivee.position_entree(
                    passage.position_bord,
                    rayon,
                    largeur,
                    hauteur,
                );
                let orientation = passage.bord_arrivee.orientation_interieure();
                let norme_v = passage.migrant.vitesse.norme();
                let vitesse = Vec2::depuis_angle(orientation) * norme_v;
                let classe = passage.migrant.genome.classe();
                let generation = passage.migrant.generation;
                let code_orig = passage.migrant.code_ilot_origine;
                let depuis = passage.depuis_ilot;

                match ilot
                    .monde
                    .accueillir_migrant(passage.migrant, position, orientation, vitesse)
                {
                    Ok(_) => {
                        ilot.migrations_entrantes += 1;
                        evenements.push(EvenementMigration {
                            temps_s,
                            depuis_ilot: noms[depuis].clone(),
                            vers_ilot: noms[rang_dest].clone(),
                            classe,
                            rayon,
                            generation,
                            code_ilot_origine: code_orig,
                        });
                    }
                    Err(migrant) => {
                        // Îlot plein : le migrant patiente dans sa file.
                        self.files[rang_dest].replacer_en_tete(PassageEnAttente {
                            migrant: *migrant,
                            bord_arrivee: passage.bord_arrivee,
                            position_bord: passage.position_bord,
                            depuis_ilot: depuis,
                        });
                        break;
                    }
                }
            }
        }

        if self.taux_reequilibrage_reservoir > 0.0 {
            self.reequilibrer_reservoirs();
        }

        evenements
    }

    /// Rééquilibre doucement les `reservoir`s libres entre îlots excédentaires
    /// et déficitaires par rapport à leur `budget_nominal`, sans jamais toucher
    /// aux créatures ni aux granules, et en conservant l'énergie totale du
    /// continent au millième exact.
    fn reequilibrer_reservoirs(&mut self) {
        let Some(premier) = self.ilots.first() else {
            return;
        };
        let dt_tranche =
            f64::from(self.pas_synchronisation) * f64::from(premier.monde.config().pas_de_temps);
        let alpha = (f64::from(self.taux_reequilibrage_reservoir) * dt_tranche).clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }

        let n = self.ilots.len();
        let mut dons_max = vec![0i64; n];
        let mut besoins = vec![0i64; n];
        let mut total_don = 0i64;
        let mut total_besoin = 0i64;

        for (i, ilot) in self.ilots.iter().enumerate() {
            let ecart =
                ilot.monde.energie_totale_exacte().milliemes() - ilot.budget_nominal.milliemes();
            if ecart > 0 {
                let don = ((ecart as f64 * alpha).floor() as i64)
                    .min(ilot.monde.reservoir().milliemes())
                    .max(0);
                dons_max[i] = don;
                total_don += don;
            } else if ecart < 0 {
                let besoin = ((-ecart as f64 * alpha).floor() as i64).max(0);
                besoins[i] = besoin;
                total_besoin += besoin;
            }
        }

        let flux = total_don.min(total_besoin);
        if flux <= 0 {
            return;
        }

        // Partage exact en millièmes (somme des prélèvements == flux == somme des ajouts).
        let repartir = |capacites: &[i64], total: i64, cible: i64| -> Vec<i64> {
            let mut parts = vec![0i64; capacites.len()];
            let mut somme = 0i64;
            for (i, &cap) in capacites.iter().enumerate() {
                if cap > 0 {
                    let p = ((i128::from(cible) * i128::from(cap)) / i128::from(total)) as i64;
                    let p = p.min(cap);
                    parts[i] = p;
                    somme += p;
                }
            }
            let mut reste = cible - somme;
            for (i, &cap) in capacites.iter().enumerate() {
                if reste == 0 {
                    break;
                }
                let marge = cap - parts[i];
                if marge > 0 {
                    let ajout = reste.min(marge);
                    parts[i] += ajout;
                    reste -= ajout;
                }
            }
            debug_assert_eq!(reste, 0);
            parts
        };

        let preleves = repartir(&dons_max, total_don, flux);
        let recus = repartir(&besoins, total_besoin, flux);
        for i in 0..n {
            if preleves[i] > 0 {
                self.ilots[i].monde.ajuster_reservoir(Energie(-preleves[i]));
            }
            if recus[i] > 0 {
                self.ilots[i].monde.ajuster_reservoir(Energie(recus[i]));
            }
        }
    }

    /// Exporte une créature d'un îlot nommé (export manuel).
    pub fn exporter_creature(&self, nom_ilot: &str, id: Identifiant) -> Option<CreatureExportee> {
        let ilot = self.ilots.iter().find(|i| i.nom == nom_ilot)?;
        ilot.monde.exporter_creature(id, &ilot.nom)
    }

    /// Importe manuellement une créature dans un îlot nommé (énergie prélevée
    /// dans le `reservoir` tampon de l'îlot).
    pub fn importer_manuelle(
        &mut self,
        nom_ilot: &str,
        export: &CreatureExportee,
    ) -> Result<Identifiant, String> {
        let Some(ilot) = self.ilots.iter_mut().find(|i| i.nom == nom_ilot) else {
            return Err(format!("îlot inconnu : '{nom_ilot}'"));
        };
        ilot.monde.importer_creature_manuelle(export)
    }

    /// Transfère directement une créature vivante d'un îlot du continent vers
    /// un autre (capture / déplacement manuel du propriétaire, étape 8a).
    ///
    /// La créature emporte son énergie exacte (`energie + energie_corps`),
    /// préservant le budget global du continent au millième près. Si l'îlot
    /// destinataire refuse (ex. population maximale atteinte), la créature est
    /// remise dans son îlot d'origine sans perte.
    pub fn transferer_creature(
        &mut self,
        depuis_ilot: usize,
        id: Identifiant,
        vers_ilot: usize,
    ) -> Result<Identifiant, String> {
        if depuis_ilot >= self.ilots.len() {
            return Err(format!("îlot d'origine invalide : {depuis_ilot}"));
        }
        if vers_ilot >= self.ilots.len() {
            return Err(format!("îlot destinataire invalide : {vers_ilot}"));
        }
        if depuis_ilot == vers_ilot {
            return Err("les îlots d'origine et de destination sont identiques".to_string());
        }
        let nom_depuis = self.ilots[depuis_ilot].nom.clone();
        let dt = self.ilots[depuis_ilot].monde.config().pas_de_temps;
        let cooldown_pas = (f64::from(self.cooldown_migration) / f64::from(dt)).ceil() as u32;
        let Some((export, pos_orig, orient_orig, vit_orig)) = self.ilots[depuis_ilot]
            .monde
            .extraire_creature_par_id(id, &nom_depuis, cooldown_pas)
        else {
            return Err(format!("créature #{id} introuvable dans '{nom_depuis}'"));
        };
        let pos_dest = self.ilots[vers_ilot]
            .monde
            .position_libre_au_hasard(export.genome.rayon);
        match self.ilots[vers_ilot].monde.accueillir_migrant(
            export,
            pos_dest,
            orient_orig,
            Vec2::ZERO,
        ) {
            Ok(nouvel_id) => {
                self.ilots[depuis_ilot].migrations_sortantes += 1;
                self.ilots[vers_ilot].migrations_entrantes += 1;
                Ok(nouvel_id)
            }
            Err(migrant) => {
                // Annulation sûre : remet la créature dans son îlot d'origine.
                let _ = self.ilots[depuis_ilot].monde.accueillir_migrant(
                    *migrant,
                    pos_orig,
                    orient_orig,
                    vit_orig,
                );
                Err(format!(
                    "îlot '{}' plein : transfert annulé",
                    self.ilots[vers_ilot].nom
                ))
            }
        }
    }

    /// Empreinte combinée et déterministe de tout l'archipel (îlots + files).
    pub fn empreinte(&self) -> u64 {
        let mut e = Empreinte::new();
        e.ecrire_u64(self.ilots.len() as u64);
        for (ilot, file) in self.ilots.iter().zip(&self.files) {
            e.ecrire_u64(ilot.monde.empreinte());
            e.ecrire_u64(file.len() as u64);
            e.ecrire_u64(file.energie_totale().milliemes() as u64);
        }
        e.valeur()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigMonde;

    fn config_ilot_test(graine: u64) -> ConfigMonde {
        let mut c = ConfigMonde {
            graine,
            largeur: 60.0,
            hauteur: 60.0,
            energie_totale_max: 20_000.0,
            debit_nourriture: 20.0,
            granules_initiales: 150,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 25;
        c.evolution.population_min = 10;
        c.evolution.population_max = 120;
        c.predation.actif = true;
        c
    }

    fn archipel_2x2_test() -> Archipel {
        let c = |g| config_ilot_test(g);
        let cfg = ConfigArchipel {
            pas_synchronisation: 15,
            cooldown_migration: 10.0,
            taux_reequilibrage_reservoir: 0.01,
            ilots: vec![
                ConfigIlot {
                    nom: "savane".into(),
                    config: c(1),
                    liens: vec![
                        ConfigLienFrontiere {
                            bord_depart: Bord::Est,
                            vers: "foret".into(),
                            bord_arrivee: None,
                            inverser: false,
                            mode: ModeFrontiere::Ouverte {
                                debit_max: 0,
                                periode_debit: 0.0,
                            },
                        },
                        ConfigLienFrontiere {
                            bord_depart: Bord::Nord,
                            vers: "polaire".into(),
                            bord_arrivee: None,
                            inverser: false,
                            mode: ModeFrontiere::PassageCyclique {
                                centre: 0.5,
                                demi_largeur: 0.3,
                                periode: 20.0,
                                duree_ouverture: 10.0,
                                phase: 0.0,
                                debit_max: 2,
                            },
                        },
                    ],
                },
                ConfigIlot {
                    nom: "foret".into(),
                    config: c(2),
                    liens: vec![
                        ConfigLienFrontiere {
                            bord_depart: Bord::Ouest,
                            vers: "savane".into(),
                            bord_arrivee: None,
                            inverser: false,
                            mode: ModeFrontiere::Ouverte {
                                debit_max: 0,
                                periode_debit: 0.0,
                            },
                        },
                        ConfigLienFrontiere {
                            bord_depart: Bord::Nord,
                            vers: "aride".into(),
                            bord_arrivee: None,
                            inverser: false,
                            mode: ModeFrontiere::Ouverte {
                                debit_max: 0,
                                periode_debit: 0.0,
                            },
                        },
                    ],
                },
                ConfigIlot {
                    nom: "polaire".into(),
                    config: c(3),
                    liens: vec![
                        ConfigLienFrontiere {
                            bord_depart: Bord::Sud,
                            vers: "savane".into(),
                            bord_arrivee: None,
                            inverser: false,
                            mode: ModeFrontiere::PassageCyclique {
                                centre: 0.5,
                                demi_largeur: 0.3,
                                periode: 20.0,
                                duree_ouverture: 10.0,
                                phase: 0.0,
                                debit_max: 2,
                            },
                        },
                        ConfigLienFrontiere {
                            bord_depart: Bord::Est,
                            vers: "aride".into(),
                            bord_arrivee: None,
                            inverser: false,
                            mode: ModeFrontiere::PassageCyclique {
                                centre: 0.5,
                                demi_largeur: 0.3,
                                periode: 20.0,
                                duree_ouverture: 10.0,
                                phase: 10.0,
                                debit_max: 2,
                            },
                        },
                    ],
                },
                ConfigIlot {
                    nom: "aride".into(),
                    config: c(4),
                    liens: vec![
                        ConfigLienFrontiere {
                            bord_depart: Bord::Sud,
                            vers: "foret".into(),
                            bord_arrivee: None,
                            inverser: false,
                            mode: ModeFrontiere::Ouverte {
                                debit_max: 0,
                                periode_debit: 0.0,
                            },
                        },
                        ConfigLienFrontiere {
                            bord_depart: Bord::Ouest,
                            vers: "polaire".into(),
                            bord_arrivee: None,
                            inverser: false,
                            mode: ModeFrontiere::PassageCyclique {
                                centre: 0.5,
                                demi_largeur: 0.3,
                                periode: 20.0,
                                duree_ouverture: 10.0,
                                phase: 10.0,
                                debit_max: 2,
                            },
                        },
                    ],
                },
            ],
        };
        Archipel::nouveau(cfg, None).unwrap()
    }

    #[test]
    fn archipel_conserve_exactement_l_energie_globale_avec_migrations_et_est_deterministe() {
        let mut a = archipel_2x2_test();
        let mut b = archipel_2x2_test();
        let budget = a.budget_energie_exact();
        let mut total_migrations = 0usize;

        for _ in 0..80 {
            let ev_a = a.avancer_tranche();
            let ev_b = b.avancer_tranche();
            assert_eq!(ev_a, ev_b, "migrations déterministes");
            total_migrations += ev_a.len();
            assert_eq!(
                a.energie_totale_exacte(),
                budget,
                "conservation stricte au niveau du continent"
            );
        }
        assert_eq!(a.empreinte(), b.empreinte(), "archipel déterministe");
        assert!(
            total_migrations > 0,
            "au moins une migration attendue sur 40 s dans un 2×2 de 60×60"
        );
    }

    #[test]
    fn import_manuel_preleve_le_reservoir_tampon_et_refuse_si_insuffisant() {
        let mut a = archipel_2x2_test();
        let id = a.ilots[0].monde.creatures()[0].id;
        let export = a.exporter_creature("savane", id).unwrap();
        let avant_pop = a.ilots[1].monde.creatures().len();
        let budget = a.budget_energie_exact();

        let nouvel_id = a.importer_manuelle("foret", &export).unwrap();
        assert_eq!(a.ilots[1].monde.creatures().len(), avant_pop + 1);
        assert_eq!(a.energie_totale_exacte(), budget, "énergie globale intacte");
        assert!(
            a.ilots[1]
                .monde
                .creatures()
                .iter()
                .any(|c| c.id == nouvel_id && c.ilot_origine == 1)
        );

        // Si le réservoir d'un monde est insuffisant, l'import échoue proprement.
        let mut petit = ConfigMonde {
            energie_totale_max: 50.0,
            granules_initiales: 0,
            ..ConfigMonde::default()
        };
        petit.creatures.nombre = 0;
        let mut m = Monde::nouveau(petit).unwrap();
        assert!(m.importer_creature_manuelle(&export).is_err());
        assert_eq!(m.creatures().len(), 0);
    }

    #[test]
    fn passage_cyclique_respecte_ouverture_et_debit_max() {
        let mode = ModeFrontiere::PassageCyclique {
            centre: 0.5,
            demi_largeur: 0.2,
            periode: 100.0,
            duree_ouverture: 20.0,
            phase: 0.0,
            debit_max: 3,
        };
        assert_eq!(mode.fenetre_ouverte(0.0), Some((0.3, 0.7, 0)));
        assert_eq!(mode.fenetre_ouverte(19.9), Some((0.3, 0.7, 0)));
        assert_eq!(mode.fenetre_ouverte(20.0), None);
        assert_eq!(mode.fenetre_ouverte(99.9), None);
        assert_eq!(mode.fenetre_ouverte(100.0), Some((0.3, 0.7, 1)));
    }

    #[test]
    fn reequilibrage_reservoirs_corrige_un_desequilibre_en_conservant_l_energie_exacte() {
        let mut a = archipel_2x2_test();
        let budget = a.budget_energie_exact();
        // Simuler un fort siphon énergétique : îlot 0 déficitaire, îlot 3 excédentaire.
        a.ilots[0].monde.ajuster_reservoir(Energie(-5_000_000));
        a.ilots[3].monde.ajuster_reservoir(Energie(5_000_000));
        let ecart_avant = (a.ilots[3].monde.energie_totale_exacte().milliemes()
            - a.ilots[3].budget_nominal.milliemes())
        .abs();
        assert_eq!(a.energie_totale_exacte(), budget);

        for _ in 0..40 {
            a.avancer_tranche();
            assert_eq!(a.energie_totale_exacte(), budget);
        }

        let ecart_apres = (a.ilots[3].monde.energie_totale_exacte().milliemes()
            - a.ilots[3].budget_nominal.milliemes())
        .abs();
        assert!(
            ecart_apres < ecart_avant,
            "le rééquilibrage doit résorber le siphon ({ecart_apres} < {ecart_avant})"
        );
    }

    #[test]
    fn avancer_pas_par_pas_donne_exactement_la_meme_empreinte_que_par_tranches() {
        let mut par_tranches = archipel_2x2_test();
        let mut pas_a_pas = archipel_2x2_test();
        let pas_synchro = par_tranches.pas_synchronisation;
        for _ in 0..4 {
            par_tranches.avancer_tranche();
        }
        // Avance par paquets irréguliers (1, 3, 7…) totalisant 4 tranches exactes.
        let mut total = 4 * pas_synchro;
        let tailles = [1u32, 3, 7, 2, 5];
        let mut k = 0usize;
        while total > 0 {
            let n = tailles[k % tailles.len()].min(total);
            pas_a_pas.avancer_pas_avec(n, |ilots, nb| {
                for ilot in ilots.iter_mut() {
                    for _ in 0..nb {
                        ilot.monde.pas();
                    }
                }
            });
            total -= n;
            k += 1;
        }
        assert_eq!(pas_a_pas.empreinte(), par_tranches.empreinte());
        assert_eq!(
            pas_a_pas.energie_totale_exacte(),
            pas_a_pas.budget_energie_exact()
        );
    }

    #[test]
    fn transferer_creature_conserve_exactement_l_energie_du_continent() {
        let mut a = archipel_2x2_test();
        let budget = a.budget_energie_exact();
        let id = a.ilots[0].monde.creatures()[0].id;
        let pop0_avant = a.ilots[0].monde.creatures().len();
        let pop2_avant = a.ilots[2].monde.creatures().len();

        let nouvel_id = a.transferer_creature(0, id, 2).unwrap();
        assert_ne!(nouvel_id, 0);
        assert_eq!(a.ilots[0].monde.creatures().len(), pop0_avant - 1);
        assert_eq!(a.ilots[2].monde.creatures().len(), pop2_avant + 1);
        assert_eq!(a.energie_totale_exacte(), budget);
        assert!(a.transferer_creature(0, id, 2).is_err());
        assert!(a.transferer_creature(2, nouvel_id, 2).is_err());
    }

    /// Topologie fermée *Cubed Sphere* à 6 faces (étape 9b) :
    /// 4 faces équatoriales (savane, foret, ocean, aride) + 2 pôles (arctique, antarctique),
    /// 24 liens dirigés (12 arêtes du cube) incluant rotations 90° et inversions aux pôles.
    fn planete_6faces_test() -> Archipel {
        let lien = |bord_depart, vers: &str, bord_arrivee, inverser| ConfigLienFrontiere {
            bord_depart,
            vers: vers.to_string(),
            bord_arrivee: Some(bord_arrivee),
            inverser,
            mode: ModeFrontiere::Ouverte {
                debit_max: 0,
                periode_debit: 0.0,
            },
        };
        let cfg_face = |graine| config_ilot_test(graine);
        let config = ConfigArchipel {
            pas_synchronisation: 10,
            cooldown_migration: 1.0,
            taux_reequilibrage_reservoir: 0.02,
            ilots: vec![
                ConfigIlot {
                    nom: "savane".to_string(),
                    config: cfg_face(101),
                    liens: vec![
                        lien(Bord::Est, "foret", Bord::Ouest, false),
                        lien(Bord::Ouest, "aride", Bord::Est, false),
                        lien(Bord::Nord, "arctique", Bord::Sud, false),
                        lien(Bord::Sud, "antarctique", Bord::Nord, false),
                    ],
                },
                ConfigIlot {
                    nom: "foret".to_string(),
                    config: cfg_face(102),
                    liens: vec![
                        lien(Bord::Ouest, "savane", Bord::Est, false),
                        lien(Bord::Est, "ocean", Bord::Ouest, false),
                        lien(Bord::Nord, "arctique", Bord::Est, false),
                        lien(Bord::Sud, "antarctique", Bord::Est, true),
                    ],
                },
                ConfigIlot {
                    nom: "ocean".to_string(),
                    config: cfg_face(103),
                    liens: vec![
                        lien(Bord::Ouest, "foret", Bord::Est, false),
                        lien(Bord::Est, "aride", Bord::Ouest, false),
                        lien(Bord::Nord, "arctique", Bord::Nord, true),
                        lien(Bord::Sud, "antarctique", Bord::Sud, true),
                    ],
                },
                ConfigIlot {
                    nom: "aride".to_string(),
                    config: cfg_face(104),
                    liens: vec![
                        lien(Bord::Ouest, "ocean", Bord::Est, false),
                        lien(Bord::Est, "savane", Bord::Ouest, false),
                        lien(Bord::Nord, "arctique", Bord::Ouest, true),
                        lien(Bord::Sud, "antarctique", Bord::Ouest, false),
                    ],
                },
                ConfigIlot {
                    nom: "arctique".to_string(),
                    config: cfg_face(105),
                    liens: vec![
                        lien(Bord::Sud, "savane", Bord::Nord, false),
                        lien(Bord::Est, "foret", Bord::Nord, false),
                        lien(Bord::Nord, "ocean", Bord::Nord, true),
                        lien(Bord::Ouest, "aride", Bord::Nord, true),
                    ],
                },
                ConfigIlot {
                    nom: "antarctique".to_string(),
                    config: cfg_face(106),
                    liens: vec![
                        lien(Bord::Nord, "savane", Bord::Sud, false),
                        lien(Bord::Est, "foret", Bord::Sud, true),
                        lien(Bord::Sud, "ocean", Bord::Sud, true),
                        lien(Bord::Ouest, "aride", Bord::Sud, false),
                    ],
                },
            ],
        };
        Archipel::nouveau(config, None).unwrap()
    }

    #[test]
    fn planete_cubed_sphere_6_faces_conserve_energie_et_est_deterministe() {
        let mut p1 = planete_6faces_test();
        let mut p2 = planete_6faces_test();
        assert_eq!(p1.ilots.len(), 6);
        let nb_liens: usize = p1.ilots.iter().map(|i| i.liens.len()).sum();
        assert_eq!(nb_liens, 24);
        let budget = p1.budget_energie_exact();

        let mut total_migs = 0usize;
        for _ in 0..30 {
            total_migs += p1.avancer_tranche().len();
            p2.avancer_tranche();
            assert_eq!(p1.energie_totale_exacte(), budget);
        }
        assert_eq!(p1.empreinte(), p2.empreinte());
        assert!(
            total_migs > 0,
            "des migrations doivent franchir les 12 arêtes de la planète 6 faces"
        );
    }
}
