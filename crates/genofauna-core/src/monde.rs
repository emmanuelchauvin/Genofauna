//! Le monde simulé : un espace 2D fermé par des murs, avec de la nourriture
//! qui repousse depuis un réservoir d'énergie et des billes d'essai mobiles.
//!
//! L'énergie est comptée en millièmes entiers (`Energie`) : l'énergie totale
//! (granules + réservoir) reste exactement égale à `energie_totale_max`.
//!
//! Ordre d'un pas (règle du monde, voir docs/SPEC.md) :
//! 1. repousse de la nourriture (depuis le réservoir) ;
//! 2. forces (billes d'essai ; plus tard, les créatures) ;
//! 3. intégration des corps ;
//! 4. collisions avec les murs ;
//! 5. reconstruction de la grille des corps mobiles ;
//! 6. collisions entre corps ;
//! 7. retraits groupés (compactage des `Vec`) ;
//! 8. incrément du compteur de pas.

use std::f32::consts::TAU;

use rand::RngExt;

use crate::collisions::resoudre_paire;
use crate::config::{ConfigMonde, ErreurConfig};
use crate::empreinte::Empreinte;
use crate::energie::Energie;
use crate::entites::{BilleEssai, FORCE_BILLES, Granule, Identifiant, MASSE_BILLE, RAYON_BILLE};
use crate::geometrie::Vec2;
use crate::grille::GrilleSpatiale;
use crate::physique::CorpsPhysique;
use crate::rng::{self, Generateur};

/// Nombre maximal de nouveaux tirages pour placer une granule sans
/// chevauchement, après le premier essai.
const NOUVEAUX_TIRAGES_GRANULE: u32 = 10;

/// Statistiques instantanées du monde. Les énergies sont données en unités
/// décimales (converties depuis les millièmes exacts).
#[derive(Debug, Clone, PartialEq)]
pub struct Statistiques {
    /// Numéro du pas (nombre de pas effectués).
    pub pas: u64,
    /// Temps simulé, en secondes.
    pub temps_simule: f64,
    pub nombre_granules: usize,
    /// Énergie contenue dans les granules.
    pub energie_granules: f64,
    /// Énergie totale du monde (granules + réservoir) : toujours égale à
    /// `energie_totale_max`.
    pub energie_totale: f64,
    /// Réservoir : énergie libre, pas encore repoussée en granules.
    pub reservoir: f64,
    pub nombre_billes: usize,
    /// Somme des énergies cinétiques des billes.
    pub energie_cinetique_billes: f32,
}

/// L'espace 2D simulé, fermé par des murs.
#[derive(Debug, Clone)]
pub struct Monde {
    config: ConfigMonde,
    nombre_de_pas: u64,
    /// Prochain identifiant à attribuer (commence à 1).
    prochain_id: Identifiant,
    /// Générateur du monde (placement de la nourriture et des billes).
    /// Il correspond au flux 0, d'où des identifiants d'entités à partir de 1.
    generateur: Generateur,
    /// Granules, triées par identifiant croissant. Peut contenir, pendant
    /// un pas, des granules marquées `retiree` (compactées en fin de pas).
    granules: Vec<Granule>,
    /// Somme de l'énergie des granules présentes, tenue à jour à chaque
    /// ajout ou retrait.
    energie_granules: Energie,
    /// Réservoir : énergie libre, pas encore repoussée. Au démarrage, il
    /// contient `energie_totale_max`.
    reservoir: Energie,
    /// `energie_par_granule`, converti une fois pour toutes en millièmes.
    energie_par_granule: Energie,
    /// Granules marquées pour retrait pendant le pas en cours.
    retraits_en_attente: bool,
    /// Fraction de granule en attente de repousse.
    accumulateur_repousse: f32,
    /// Billes d'essai, triées par identifiant croissant.
    billes: Vec<BilleEssai>,
    grille_granules: GrilleSpatiale,
    grille_corps: GrilleSpatiale,
    /// Mémoire réutilisée par les requêtes de voisinage.
    tampon_voisins: Vec<Identifiant>,
}

impl Monde {
    /// Crée un monde à partir de sa configuration : vérifie la configuration,
    /// pose les granules initiales (dans la limite du budget), puis les
    /// billes d'essai.
    pub fn nouveau(config: ConfigMonde) -> Result<Self, ErreurConfig> {
        config.valider()?;
        let grille_granules =
            GrilleSpatiale::new(config.largeur, config.hauteur, config.taille_cellule_grille);
        let grille_corps = grille_granules.clone();
        let mut monde = Self {
            generateur: rng::creer(config.graine),
            nombre_de_pas: 0,
            prochain_id: 1,
            granules: Vec::new(),
            energie_granules: Energie::ZERO,
            reservoir: Energie::depuis_unites(config.energie_totale_max),
            energie_par_granule: Energie::depuis_unites(config.energie_par_granule),
            retraits_en_attente: false,
            accumulateur_repousse: 0.0,
            billes: Vec::new(),
            grille_granules,
            grille_corps,
            tampon_voisins: Vec::new(),
            config,
        };

        for _ in 0..monde.config.granules_initiales {
            if !monde.reservoir_permet_une_granule() {
                break;
            }
            monde.placer_granule();
        }
        for _ in 0..monde.config.billes_essai {
            monde.ajouter_bille();
        }
        Ok(monde)
    }

    /// Fait avancer la simulation d'un pas (durée : `config.pas_de_temps`).
    pub fn pas(&mut self) {
        let dt = self.config.pas_de_temps;

        // 1. Repousse de la nourriture.
        self.repousse(dt);

        // 2. Forces : chaque bille reçoit une petite force aléatoire, tirée
        //    avec son propre générateur.
        for bille in &mut self.billes {
            let angle = bille.generateur.random::<f32>() * TAU;
            let intensite = bille.generateur.random::<f32>() * FORCE_BILLES;
            bille.corps.force += Vec2::depuis_angle(angle) * intensite;
        }

        // 3. Intégration et 4. murs.
        let (largeur, hauteur) = (self.config.largeur, self.config.hauteur);
        for bille in &mut self.billes {
            bille
                .corps
                .integrer(dt, self.config.frottement, self.config.frottement_angulaire);
            bille
                .corps
                .contraindre_aux_murs(largeur, hauteur, self.config.restitution_murs);
        }

        // 5. Reconstruction de la grille des corps mobiles.
        self.grille_corps.vider();
        for bille in &self.billes {
            self.grille_corps
                .inserer(bille.id, bille.corps.position, bille.corps.rayon);
        }

        // 6. Collisions entre corps : chaque paire une seule fois, la plus
        //    petite identité d'abord, dans l'ordre croissant des identifiants.
        self.collisions_entre_corps();

        // 7. Retraits groupés : compactage des `Vec`.
        self.compacter();

        // 8. Compteur.
        self.nombre_de_pas += 1;
    }

    /// Nombre de pas effectués depuis la création du monde.
    pub fn nombre_de_pas(&self) -> u64 {
        self.nombre_de_pas
    }

    /// Configuration avec laquelle le monde a été créé.
    pub fn config(&self) -> &ConfigMonde {
        &self.config
    }

    /// Granules présentes, triées par identifiant.
    pub fn granules(&self) -> &[Granule] {
        &self.granules
    }

    /// Billes d'essai, triées par identifiant.
    pub fn billes(&self) -> &[BilleEssai] {
        &self.billes
    }

    /// Identifiants des granules dont le disque touche le disque de recherche,
    /// triés par identifiant.
    pub fn granules_proches(&self, position: Vec2, rayon: f32) -> Vec<Identifiant> {
        self.grille_granules.voisins(position, rayon)
    }

    /// Supprime la granule `id` et renvoie son énergie, qui retourne au
    /// réservoir. Renvoie `None` si elle n'existe pas (ou plus).
    ///
    /// Appelée de l'extérieur, entre deux pas : le `Vec` est compacté
    /// aussitôt, pour que `granules()` reste exact.
    pub fn retirer_granule(&mut self, id: Identifiant) -> Option<Energie> {
        let rang = self.rang_granule(id)?;
        let energie = self.marquer_granule_retiree(rang);
        self.reservoir += energie;
        self.compacter();
        Some(energie)
    }

    /// Énergie totale du monde, exacte, recalculée à partir de chaque
    /// compartiment (granules une à une + réservoir). Doit toujours valoir
    /// `energie_totale_max` : c'est l'invariant du cycle fermé.
    pub fn energie_totale_exacte(&self) -> Energie {
        let granules: Energie = self
            .granules
            .iter()
            .filter(|g| !g.retiree)
            .map(|g| g.energie)
            .sum();
        granules + self.reservoir
    }

    /// Réservoir : énergie libre, pas encore repoussée.
    pub fn reservoir(&self) -> Energie {
        self.reservoir
    }

    /// Statistiques instantanées.
    pub fn statistiques(&self) -> Statistiques {
        let energie_totale = self.energie_granules + self.reservoir;
        Statistiques {
            pas: self.nombre_de_pas,
            temps_simule: self.nombre_de_pas as f64 * f64::from(self.config.pas_de_temps),
            nombre_granules: self.granules.len(),
            energie_granules: self.energie_granules.en_unites(),
            energie_totale: energie_totale.en_unites(),
            reservoir: self.reservoir.en_unites(),
            nombre_billes: self.billes.len(),
            energie_cinetique_billes: self
                .billes
                .iter()
                .map(|b| b.corps.energie_cinetique())
                .sum(),
        }
    }

    /// Empreinte déterministe de tout l'état du monde (FNV-1a) : deux mondes
    /// identiques ont la même empreinte, sur la même machine.
    pub fn empreinte(&self) -> u64 {
        let mut e = Empreinte::new();
        e.ecrire_u64(self.nombre_de_pas);
        e.ecrire_u64(self.prochain_id);
        e.ecrire_i64(self.energie_granules.milliemes());
        e.ecrire_i64(self.reservoir.milliemes());
        e.ecrire_f32(self.accumulateur_repousse);
        e.ecrire_u128(self.generateur.get_word_pos());

        e.ecrire_u64(self.granules.len() as u64);
        for granule in &self.granules {
            e.ecrire_u64(granule.id);
            e.ecrire_f32(granule.position.x);
            e.ecrire_f32(granule.position.y);
            e.ecrire_i64(granule.energie.milliemes());
        }

        e.ecrire_u64(self.billes.len() as u64);
        for bille in &self.billes {
            let c = &bille.corps;
            e.ecrire_u64(bille.id);
            for valeur in [
                c.position.x,
                c.position.y,
                c.vitesse.x,
                c.vitesse.y,
                c.orientation,
                c.vitesse_angulaire,
                c.masse,
                c.rayon,
            ] {
                e.ecrire_f32(valeur);
            }
            e.ecrire_u128(bille.generateur.get_word_pos());
        }
        e.valeur()
    }

    // --- Fonctions internes ------------------------------------------------

    fn nouvel_identifiant(&mut self) -> Identifiant {
        let id = self.prochain_id;
        self.prochain_id += 1;
        id
    }

    /// Le réservoir contient-il assez d'énergie pour une granule ?
    fn reservoir_permet_une_granule(&self) -> bool {
        self.reservoir >= self.energie_par_granule
    }

    /// Rang de la granule `id` dans le `Vec` (encore présente, non marquée).
    fn rang_granule(&self, id: Identifiant) -> Option<usize> {
        let rang = self.granules.binary_search_by_key(&id, |g| g.id).ok()?;
        (!self.granules[rang].retiree).then_some(rang)
    }

    /// Marque la granule de rang `rang` pour retrait : elle sort tout de
    /// suite de la grille (personne ne peut plus la voir ni la manger) et
    /// du décompte des granules. Renvoie son énergie, que l'appelant doit
    /// transférer (au réservoir ou à une créature). Le `Vec` sera compacté
    /// en fin de pas.
    fn marquer_granule_retiree(&mut self, rang: usize) -> Energie {
        let granule = &mut self.granules[rang];
        debug_assert!(!granule.retiree, "granule retirée deux fois");
        granule.retiree = true;
        self.grille_granules.retirer(granule.id, granule.position);
        self.energie_granules -= granule.energie;
        self.retraits_en_attente = true;
        granule.energie
    }

    /// Retraits groupés : une seule passe `retain` retire du `Vec` toutes
    /// les granules marquées, en gardant l'ordre des identifiants.
    fn compacter(&mut self) {
        if self.retraits_en_attente {
            self.granules.retain(|g| !g.retiree);
            self.retraits_en_attente = false;
        }
    }

    /// Repousse : l'accumulateur reçoit `debit × dt` ; une granule naît par
    /// unité accumulée, tant que le réservoir le permet.
    fn repousse(&mut self, dt: f32) {
        self.accumulateur_repousse += self.config.debit_nourriture * dt;
        while self.accumulateur_repousse >= 1.0 {
            // Réservoir vide, ou aucune place trouvée : on plafonne
            // l'accumulateur à 1 pour éviter une rafale de repousse plus tard.
            if !self.reservoir_permet_une_granule() || !self.placer_granule() {
                self.accumulateur_repousse = self.accumulateur_repousse.min(1.0);
                return;
            }
            self.accumulateur_repousse -= 1.0;
        }
    }

    /// Tire une position libre (à `rayon_granule` des murs, sans chevaucher
    /// une autre granule) et y crée une granule, dont l'énergie est prise
    /// dans le réservoir. Jusqu'à 1 + 10 tirages ; renvoie `false` si aucun
    /// n'a abouti. L'appelant vérifie d'abord que le réservoir suffit.
    fn placer_granule(&mut self) -> bool {
        let r = self.config.rayon_granule;
        let (largeur, hauteur) = (self.config.largeur, self.config.hauteur);
        for _ in 0..=NOUVEAUX_TIRAGES_GRANULE {
            let position = Vec2::new(
                self.generateur.random_range(r..largeur - r),
                self.generateur.random_range(r..hauteur - r),
            );
            if self.position_libre_pour_granule(position) {
                self.reservoir -= self.energie_par_granule;
                self.creer_granule(position);
                return true;
            }
        }
        false
    }

    /// Aucune granule présente ne chevauche une granule placée en `position`.
    fn position_libre_pour_granule(&mut self, position: Vec2) -> bool {
        self.grille_granules.voisins_dans(
            position,
            self.config.rayon_granule,
            &mut self.tampon_voisins,
        );
        self.tampon_voisins.is_empty()
    }

    /// Crée une granule d'`energie_par_granule` en `position`. L'énergie doit
    /// déjà avoir été retirée de son compartiment d'origine par l'appelant.
    fn creer_granule(&mut self, position: Vec2) {
        let id = self.nouvel_identifiant();
        let energie = self.energie_par_granule;
        self.granules.push(Granule {
            id,
            position,
            energie,
            retiree: false,
        });
        self.grille_granules
            .inserer(id, position, self.config.rayon_granule);
        self.energie_granules += energie;
    }

    /// Crée une bille d'essai immobile, à une position tirée au hasard.
    fn ajouter_bille(&mut self) {
        let id = self.nouvel_identifiant();
        let r = RAYON_BILLE;
        let position = Vec2::new(
            self.generateur.random_range(r..self.config.largeur - r),
            self.generateur.random_range(r..self.config.hauteur - r),
        );
        self.billes.push(BilleEssai {
            id,
            corps: CorpsPhysique::new(position, MASSE_BILLE, RAYON_BILLE),
            generateur: rng::deriver(self.config.graine, id),
        });
    }

    fn collisions_entre_corps(&mut self) {
        let mut voisins = std::mem::take(&mut self.tampon_voisins);
        for i in 0..self.billes.len() {
            let (id, position, rayon) = {
                let b = &self.billes[i];
                (b.id, b.corps.position, b.corps.rayon)
            };
            self.grille_corps
                .voisins_dans(position, rayon, &mut voisins);
            for &autre in voisins.iter().filter(|&&autre| autre > id) {
                // Les billes sont triées par identifiant et `autre > id` :
                // son rang est donc après `i`.
                let j = match self.billes[i + 1..].binary_search_by_key(&autre, |b| b.id) {
                    Ok(rang) => i + 1 + rang,
                    Err(_) => continue,
                };
                let (avant, apres) = self.billes.split_at_mut(j);
                resoudre_paire(&mut avant[i].corps, &mut apres[0].corps);
            }
        }
        self.tampon_voisins = voisins;
    }
}

#[cfg(test)]
mod tests {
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
}
