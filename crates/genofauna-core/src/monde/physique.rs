//! Forces motrices, intégration, collisions et accès aux corps physiques.

use super::*;

impl Monde {
    /// 4. Forces. Chaque déplaceur pousse dans sa direction (repère local),
    ///    avec une intensité `commande × force_deplaceur × force` (`force` :
    ///    le facteur propre au déplaceur, 1 pour le corps fixe) ; la poussée,
    ///    appliquée à la position du déplaceur, produit aussi un couple.
    ///    Pour le corps fixe : force = `(c_g + c_d) × F` vers l'avant,
    ///    couple = `(c_d − c_g) × F × rayon`. Les billes reçoivent leur
    ///    poussée aléatoire.
    pub(super) fn appliquer_forces(&mut self) {
        let force_max = self.config.creatures.force_deplaceur;
        let dt = self.config.pas_de_temps;
        let vieillissement_actif = self.config.vieillissement.actif();
        let vie_interieure_actif = self.config.vie_interieure.actif;
        for creature in &mut self.creatures {
            let mut force_effective = if vieillissement_actif {
                force_max
                    * self
                        .config
                        .vieillissement
                        .facteur_force(creature.age as f32 * dt, creature.genome.rayon)
            } else {
                force_max
            };
            if vie_interieure_actif {
                force_effective *= self.config.vie_interieure.facteur_force(creature.fatigue);
            }
            if self.config.cognition.actif && creature.genome.camouflage > 0.0 {
                force_effective *= self
                    .config
                    .cognition
                    .facteur_force(creature.genome.camouflage);
            }
            if self.config.ecologie.actif && creature.empoisonnement > 0.0 {
                force_effective *= self
                    .config
                    .ecologie
                    .facteur_force_poison(creature.empoisonnement);
            }
            if self.config.vol.actif && creature.hauteur_vol > 0.5 {
                force_effective *= self.config.vol.facteur_poussee_vol(creature.genome.vol);
            } else if let Some(terrain) = &self.terrain {
                force_effective *= terrain.facteur_propulsion(
                    creature.corps.position,
                    creature.corps.orientation,
                    creature.genome.aquatique,
                );
            }
            let orientation = creature.corps.orientation;
            let mut force = Vec2::ZERO;
            let mut couple = 0.0;
            for (organe, &commande) in creature
                .plan
                .organes_de_type(TypeOrgane::Deplaceur)
                .zip(&creature.commandes)
            {
                let poussee = Vec2::depuis_angle(organe.orientation)
                    * (commande * force_effective * organe.force);
                force += poussee.tourner(orientation);
                couple += produit_vectoriel(organe.position, poussee);
            }
            creature.corps.force += force;
            creature.corps.couple += couple;
        }
        for bille in &mut self.billes {
            let angle = bille.generateur.random::<f32>() * TAU;
            let intensite = bille.generateur.random::<f32>() * FORCE_BILLES;
            bille.corps.force += Vec2::depuis_angle(angle) * intensite;
        }
    }

    /// 5. Intégration des corps et 6. collisions avec les murs.
    pub(super) fn integrer_et_contraindre(&mut self, dt: f32) {
        let c = &self.config;
        let terrain = self.terrain.as_ref();
        let vol_actif = c.vol.actif;
        let nb_canaux = c.nombre_canaux();
        for cr in &mut self.creatures {
            let pos_avant = cr.corps.position;
            cr.corps.integrer(dt, c.frottement, c.frottement_angulaire);
            cr.corps
                .contraindre_aux_murs(c.largeur, c.hauteur, c.restitution_murs);
            if vol_actif && c.vol.peut_voler(cr.genome.vol) {
                let nb_moteurs = cr.commandes.len().min(2);
                let effort = if nb_moteurs == 0 {
                    0.0
                } else {
                    cr.commandes[..nb_moteurs].iter().sum::<f32>() / nb_moteurs as f32
                };
                let sur_obstacle = terrain.is_some_and(|t| {
                    !t.est_praticable_pour(cr.corps.position, cr.genome.aquatique)
                });
                let est_carn = cr.genome.machoire.is_some() && cr.genome.regime >= 0.5;
                let canal_cible = if est_carn && nb_canaux >= 3 { 1 } else { 0 };
                let mut attrait_sol = 0.0f32;
                let nb_yeux = cr.yeux_precalcules.len();
                for o in 0..nb_yeux {
                    let idx = crate::perception::numero_entree(o, canal_cible, nb_canaux);
                    if let Some(&v) = cr.entrees.get(idx)
                        && v > attrait_sol
                    {
                        attrait_sol = v;
                    }
                }
                // Hystérésis naturelle de repos : un oiseau essoufflé (`fatigue >= 0,78`) se pose
                // et reste au sol jusqu'à avoir repris son souffle (`fatigue <= 0,30`), sauf
                // au-dessus d'un obstacle ou de l'eau (`sur_obstacle`).
                let doit_se_reposer =
                    cr.fatigue >= 0.78 || (cr.hauteur_vol <= 0.5 && cr.fatigue > 0.30);
                let veut_piquer =
                    !sur_obstacle && (attrait_sol > 0.35 || effort <= 0.28 || doit_se_reposer);
                let h_cible = if veut_piquer {
                    0.0
                } else {
                    c.vol.altitude_croisiere(cr.genome.vol)
                };
                if cr.hauteur_vol < h_cible {
                    cr.hauteur_vol = (cr.hauteur_vol + 8.0 * dt).min(h_cible);
                } else if cr.hauteur_vol > h_cible {
                    cr.hauteur_vol = (cr.hauteur_vol - 12.0 * dt).max(h_cible);
                }
            }
            if !vol_actif || cr.hauteur_vol <= 1.0 {
                repousser_des_obstacles(&mut cr.corps, &self.obstacles, c.restitution_murs);
                if c.objets_physiques.actif && !self.objets_physiques.is_empty() {
                    repousser_corps_des_objets(
                        &mut cr.corps,
                        &self.objets_physiques,
                        cr.objet_physique_porte,
                        c.restitution_murs,
                    );
                }
                if let Some(t) = terrain {
                    t.contraindre_corps_pour(
                        &mut cr.corps,
                        pos_avant,
                        c.restitution_murs,
                        cr.genome.aquatique,
                    );
                }
            }
        }
        for b in &mut self.billes {
            let pos_avant = b.corps.position;
            b.corps.integrer(dt, c.frottement, c.frottement_angulaire);
            b.corps
                .contraindre_aux_murs(c.largeur, c.hauteur, c.restitution_murs);
            repousser_des_obstacles(&mut b.corps, &self.obstacles, c.restitution_murs);
            if let Some(t) = terrain {
                t.contraindre_corps(&mut b.corps, pos_avant, c.restitution_murs);
            }
        }
        self.grille_corps_a_jour = false;
    }

    /// 7. Reconstruction de la grille plate des corps mobiles.
    pub(super) fn reconstruire_grille_corps(&mut self) {
        let mut rayon_max = 0.0f32;
        for c in &self.creatures {
            rayon_max = rayon_max.max(c.corps.rayon);
        }
        for b in &self.billes {
            rayon_max = rayon_max.max(b.corps.rayon);
        }
        let creatures_iter = self.creatures.iter().enumerate().map(|(rang, creature)| {
            let c = &creature.corps;
            (
                c.position,
                EntreeCorps {
                    id: creature.id,
                    position: c.position,
                    rayon: c.rayon,
                    rang: rang as u32,
                },
            )
        });
        let billes_iter = self.billes.iter().map(|bille| {
            let c = &bille.corps;
            (
                c.position,
                EntreeCorps {
                    id: bille.id,
                    position: c.position,
                    rayon: c.rayon,
                    rang: u32::MAX,
                },
            )
        });
        self.grille_corps
            .reconstruire(rayon_max, creatures_iter.chain(billes_iter));
        self.grille_corps_a_jour = true;
    }

    /// 8. Collisions entre corps (créatures et billes mélangées) : tous les
    ///    corps par identifiant croissant ; chaque paire une seule fois, la
    ///    plus petite identité d'abord ; voisins trouvés par la grille.
    pub(super) fn collisions_entre_corps(&mut self) {
        let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);
        let mut collision = false;

        if self.billes.is_empty() {
            // Chemin rapide : `creatures` est déjà trié par `id` croissant et
            // chaque voisin fournit son `rang` direct sans recherche binaire.
            for i in 0..self.creatures.len() {
                let (id, position, rayon) = {
                    let c = &self.creatures[i];
                    (c.id, c.corps.position, c.corps.rayon)
                };
                self.grille_corps
                    .voisins_rangs_dans(position, rayon, &mut voisins);
                for &(autre_id, rang_autre) in &voisins {
                    if autre_id > id {
                        let (a, b) = deux_elements_mut(&mut self.creatures, i, rang_autre as usize);
                        resoudre_paire(&mut a.corps, &mut b.corps);
                        collision = true;
                    }
                }
            }
        } else {
            let mut ordre = std::mem::take(&mut self.ordre_corps);
            ordre.clear();
            ordre.extend(
                self.creatures
                    .iter()
                    .enumerate()
                    .map(|(rang, c)| (c.id, Place::Creature(rang))),
            );
            ordre.extend(
                self.billes
                    .iter()
                    .enumerate()
                    .map(|(rang, b)| (b.id, Place::Bille(rang))),
            );
            ordre.sort_unstable_by_key(|&(id, _)| id);

            for &(id, place) in &ordre {
                let (position, rayon) = {
                    let c = self.corps_a(place);
                    (c.position, c.rayon)
                };
                self.grille_corps
                    .voisins_rangs_dans(position, rayon, &mut voisins);
                for &(autre_id, rang_autre) in &voisins {
                    if autre_id > id {
                        let place_autre = if rang_autre != u32::MAX {
                            Place::Creature(rang_autre as usize)
                        } else {
                            self.place(autre_id)
                        };
                        let (a, b) = self.deux_corps_mut(place, place_autre);
                        resoudre_paire(a, b);
                        collision = true;
                    }
                }
            }
            self.ordre_corps = ordre;
        }

        if collision {
            self.grille_corps_a_jour = false;
        }
        self.tampon_voisins_rangs = voisins;
    }

    /// Où se trouve le corps mobile d'identifiant `id`.
    pub(super) fn place(&self, id: Identifiant) -> Place {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            return Place::Creature(rang);
        }
        let rang = self
            .billes
            .binary_search_by_key(&id, |b| b.id)
            .expect("corps mobile présent dans la grille");
        Place::Bille(rang)
    }

    pub(super) fn corps_a(&self, place: Place) -> &CorpsPhysique {
        match place {
            Place::Creature(rang) => &self.creatures[rang].corps,
            Place::Bille(rang) => &self.billes[rang].corps,
        }
    }

    /// Deux corps mobiles distincts, modifiables en même temps.
    pub(super) fn deux_corps_mut(
        &mut self,
        a: Place,
        b: Place,
    ) -> (&mut CorpsPhysique, &mut CorpsPhysique) {
        match (a, b) {
            (Place::Creature(i), Place::Creature(j)) => {
                let (x, y) = deux_elements_mut(&mut self.creatures, i, j);
                (&mut x.corps, &mut y.corps)
            }
            (Place::Bille(i), Place::Bille(j)) => {
                let (x, y) = deux_elements_mut(&mut self.billes, i, j);
                (&mut x.corps, &mut y.corps)
            }
            (Place::Creature(i), Place::Bille(j)) => {
                (&mut self.creatures[i].corps, &mut self.billes[j].corps)
            }
            (Place::Bille(i), Place::Creature(j)) => {
                (&mut self.billes[i].corps, &mut self.creatures[j].corps)
            }
        }
    }
}

/// Emplacement d'un corps mobile : rang dans la liste des créatures ou
/// dans celle des billes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Creature(usize),
    Bille(usize),
}

/// Deux éléments distincts d'une liste, modifiables en même temps.
pub(super) fn deux_elements_mut<T>(liste: &mut [T], i: usize, j: usize) -> (&mut T, &mut T) {
    assert_ne!(i, j, "un corps ne se heurte pas lui-même");
    if i < j {
        let (avant, apres) = liste.split_at_mut(j);
        (&mut avant[i], &mut apres[0])
    } else {
        let (avant, apres) = liste.split_at_mut(i);
        (&mut apres[0], &mut avant[j])
    }
}
