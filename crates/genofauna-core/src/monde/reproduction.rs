//! Reproduction asexuée/sexuée, planchers de population, archive et instanciation.

use super::*;

impl Monde {
    /// 13. Reproduction (évolution active). Les créatures, par identifiant
    ///     croissant, se reproduisent si leur réserve atteint
    ///     `seuil_reproduction`, si leur âge atteint `age_min_reproduction` et
    ///     si la population est sous `population_max`. Le génome du petit est
    ///     celui du parent, muté avec le générateur du petit
    ///     (`rng::deriver(graine, identifiant du petit)`). Le parent paie
    ///     tout : l'énergie initiale et l'énergie du corps du petit lui sont
    ///     prises et passent au petit, `cout_reproduction` va au réservoir.
    ///     S'il ne peut pas tout payer en gardant de la réserve, il attend ;
    ///     il attend aussi tant qu'il ne lui resterait pas au moins
    ///     `reserve_apres_naissance` (réglage R1 de l'étape 5c ; 0 par
    ///     défaut, sans effet). Un juvénile (croissance, étape 5c) ne se
    ///     reproduit pas. Le petit naît juste derrière le parent, avec la
    ///     même orientation, en fin de liste (les identifiants restent
    ///     croissants) ; il ne se reproduit pas pendant ce pas. Avec la
    ///     croissance, il naît juvénile, à `fraction_naissance` de sa taille
    ///     adulte.
    pub(super) fn reproduction(&mut self) {
        if self.config.reproduction.actif {
            self.reproduction_sexuee();
            return;
        }
        let e = &self.config.evolution;
        let seuil = Energie::depuis_unites(e.seuil_reproduction);
        let cout_reproduction = Energie::depuis_unites(e.cout_reproduction);
        let age_min =
            (f64::from(e.age_min_reproduction) / f64::from(self.config.pas_de_temps)).ceil() as u64;
        let population_max = e.population_max as usize;
        let energie_initiale = Energie::depuis_unites(self.config.creatures.energie_initiale);
        let reserve_gardee = Energie::depuis_unites(e.reserve_apres_naissance);
        let nombre = self.creatures.len();
        for i in 0..nombre {
            if self.creatures.len() >= population_max {
                break;
            }
            let parent = &self.creatures[i];
            if parent.energie < seuil || parent.age < age_min || parent.en_croissance {
                continue;
            }
            // Le petit prendra le prochain identifiant ; son génome est muté
            // avec son propre générateur.
            let mut generateur = rng::deriver(self.config.graine, self.prochain_id);
            let mut genome = parent.genome.clone();
            mutation::muter_tout_v2(
                &mut genome,
                &self.config.evolution,
                &self.config.predation,
                &self.config.vie_interieure,
                &self.config.climat,
                &self.config.flore,
                &self.config.social,
                &self.config.niche,
                &self.config.culture,
                &self.config.memoire_sociale,
                &self.config.outils,
                &self.config.memoire_rapide,
                &self.config.objets_physiques,
                &mut generateur,
            );
            mutation::muter_aquatique(&mut genome, &self.config.terrain, &mut generateur);
            mutation::muter_vol(&mut genome, &self.config.vol, &mut generateur);
            mutation::muter_cognition(&mut genome, &self.config.cognition, &mut generateur);
            mutation::muter_ecologie(&mut genome, &self.config.ecologie, &mut generateur);
            // Mutation morphologique sur un sous-générateur dédié (active en mode
            // planète 3D / écologie 8b) : 100 % déterministe, zéro impact sur les
            // tirages physiques ni sur les empreintes historiques.
            if self.config.evolution.proba_perturber_corps > 0.0
                && (self.config.terrain.actif
                    || self.config.flore.actif
                    || self.config.social.actif)
            {
                let mut gen_morph =
                    rng::deriver(self.config.graine ^ 0x4D4F_5250, self.prochain_id);
                mutation::muter_morphologie(
                    &mut genome,
                    parent.fondateur,
                    parent.ilot_origine,
                    &mut gen_morph,
                );
            }
            // Garde-fou biologique : un petit ne peut pas naître bloqué hors de
            // son milieu (un aquatique pur naît dans l'eau, un terrestre sur terre).
            if let Some(terrain) = &self.terrain
                && terrain.vie_aquatique()
                && !terrain.est_praticable_pour(parent.corps.position, genome.aquatique)
            {
                if terrain.est_dans_l_eau(parent.corps.position) {
                    genome.aquatique = genome.aquatique.max(self.config.terrain.seuil_terrestre);
                } else {
                    genome.aquatique = genome.aquatique.min(self.config.terrain.seuil_aquatique);
                }
            }
            let prix =
                energie_initiale + genome.energie_corps(&self.config.creatures) + cout_reproduction;
            if parent.energie <= prix {
                continue;
            }
            // Réglage R1 : garder `reserve_apres_naissance` une fois le petit
            // payé. À 0, la condition ne retient jamais personne (la réserve
            // restante est déjà strictement positive).
            if parent.energie - prix < reserve_gardee {
                continue;
            }
            // Taille de naissance : `fraction_naissance` de l'adulte (1 sans
            // croissance, et le rayon est alors exactement celui du gène).
            let croissance = &self.config.croissance;
            let facteur_naissance = croissance.facteur(0.0);
            let rayon_naissance = if croissance.active() {
                genome.rayon * facteur_naissance
            } else {
                genome.rayon
            };
            let position = self.derriere_pour(parent, rayon_naissance, genome.aquatique);
            let orientation = parent.corps.orientation;
            let (parent_id, generation, fondateur, ilot_origine) = (
                parent.id,
                parent.generation + 1,
                parent.fondateur,
                parent.ilot_origine,
            );
            let cout_cerveau = self.prix_cerveau(&genome);
            let id = self.nouvel_identifiant();
            let mut petit = Creature::depuis_genome_complet_v2(
                id,
                position,
                orientation,
                genome,
                false,
                &self.config.creatures,
                &self.config.predation,
                &self.config.vie_interieure,
                &self.config.social,
                &self.config.niche,
                &self.config.culture,
                &self.config.memoire_sociale,
                &self.config.outils,
                &self.config.memoire_rapide,
                &self.config.objets_physiques,
                generateur,
            )
            .expect("une mutation garde le génome valide");
            petit.origine = OrigineCreature::Reproduction;
            petit.parent = Some(parent_id);
            petit.generation = generation;
            petit.fondateur = fondateur;
            petit.ilot_origine = ilot_origine;
            petit.cout_cerveau = cout_cerveau;
            if self.config.croissance.active() {
                petit.prendre_taille(facteur_naissance);
                petit.en_croissance = true;
            }
            let parent = &mut self.creatures[i];
            parent.energie -= petit.energie_totale() + cout_reproduction;
            parent.bilan.donne_aux_petits += petit.energie_totale() + cout_reproduction;
            parent.descendants += 1;
            self.reservoir += cout_reproduction;
            self.cumuls.naissances += 1;
            self.inscrire(petit);
        }
    }

    /// 13 bis. Reproduction sexuée sur rencontre, croisement NEAT et partage
    ///         exact du coût énergétique entre les deux parents (étape 10a).
    pub(super) fn reproduction_sexuee(&mut self) {
        if !self.grille_corps_a_jour {
            self.reconstruire_grille_corps();
        }
        let e = &self.config.evolution;
        let repro = self.config.reproduction.clone();
        let seuil = Energie::depuis_unites(e.seuil_reproduction);
        let seuil_partenaire = Energie::depuis_unites(repro.seuil_energie_partenaire);
        let cout_reproduction = Energie::depuis_unites(e.cout_reproduction);
        let age_min =
            (f64::from(e.age_min_reproduction) / f64::from(self.config.pas_de_temps)).ceil() as u64;
        let population_max = e.population_max as usize;
        let energie_initiale = Energie::depuis_unites(self.config.creatures.energie_initiale);
        let reserve_gardee = Energie::depuis_unites(e.reserve_apres_naissance);
        let rayon_acc2 = repro.rayon_accouplement * repro.rayon_accouplement;
        let nombre = self.creatures.len();
        let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);
        let mut utilises = vec![false; nombre];
        // Effectif courant par espèce pour le repli asexué facultatif (anti effet Allee
        // pour les espèces rares : prédateurs, oiseaux, fondateurs migrants).
        let mut effectifs_especes: std::collections::BTreeMap<u32, u32> =
            std::collections::BTreeMap::new();
        if repro.repli_asexue_seuil_pop > 0 {
            for c in &self.creatures {
                *effectifs_especes.entry(c.espece_id).or_insert(0) += 1;
            }
        }

        for i in 0..nombre {
            if self.creatures.len() >= population_max {
                break;
            }
            if utilises[i] {
                continue;
            }
            let (pos_a, hauteur_a, energie_a) = {
                let p = &self.creatures[i];
                if p.energie < seuil || p.age < age_min || p.en_croissance {
                    continue;
                }
                (p.corps.position, p.hauteur_vol, p.energie)
            };

            // Recherche du partenaire adulte compatible le plus proche génétiquement
            // (départagé par identifiant croissant pour un déterminisme strict).
            self.grille_corps
                .voisins_rangs_dans(pos_a, repro.rayon_accouplement, &mut voisins);
            let mut meilleur: Option<(usize, f32, Identifiant)> = None;
            for &(autre_id, rang_autre) in &voisins {
                if rang_autre == u32::MAX {
                    continue;
                }
                let j = rang_autre as usize;
                if j >= nombre || j == i || utilises[j] {
                    continue;
                }
                let cand = &self.creatures[j];
                if cand.en_croissance || cand.age < age_min || cand.energie < seuil_partenaire {
                    continue;
                }
                if (cand.corps.position - pos_a).norme_carre() > rayon_acc2 {
                    continue;
                }
                if (cand.hauteur_vol - hauteur_a).abs() > crate::vol::HAUTEUR_CONTACT_VOL {
                    continue;
                }
                let d = crate::reproduction::distance_genetique(
                    &self.creatures[i].genome,
                    &cand.genome,
                    &repro,
                );
                if d <= repro.seuil_speciation {
                    match meilleur {
                        None => meilleur = Some((j, d, autre_id)),
                        Some((_, d_best, id_best))
                            if d < d_best || ((d - d_best).abs() < 1e-6 && autre_id < id_best) =>
                        {
                            meilleur = Some((j, d, autre_id));
                        }
                        _ => {}
                    }
                }
            }

            if let Some((j, _, _)) = meilleur {
                let a_plus_fort = energie_a >= self.creatures[j].energie;
                let mut generateur = rng::deriver(self.config.graine, self.prochain_id);
                let mut genome = crate::reproduction::croiser_genomes_modulaire(
                    &self.creatures[i].genome,
                    &self.creatures[j].genome,
                    a_plus_fort,
                    self.config.reproduction.proba_greffage_modulaire,
                    self.config.vie_interieure.memoire_recurrente,
                    &mut generateur,
                );
                mutation::muter_tout_v2(
                    &mut genome,
                    &self.config.evolution,
                    &self.config.predation,
                    &self.config.vie_interieure,
                    &self.config.climat,
                    &self.config.flore,
                    &self.config.social,
                    &self.config.niche,
                    &self.config.culture,
                    &self.config.memoire_sociale,
                    &self.config.outils,
                    &self.config.memoire_rapide,
                    &self.config.objets_physiques,
                    &mut generateur,
                );
                mutation::muter_aquatique(&mut genome, &self.config.terrain, &mut generateur);
                mutation::muter_vol(&mut genome, &self.config.vol, &mut generateur);
                mutation::muter_cognition(&mut genome, &self.config.cognition, &mut generateur);
                mutation::muter_ecologie(&mut genome, &self.config.ecologie, &mut generateur);
                let (fondateur_ref, ilot_ref) = if a_plus_fort {
                    (self.creatures[i].fondateur, self.creatures[i].ilot_origine)
                } else {
                    (self.creatures[j].fondateur, self.creatures[j].ilot_origine)
                };
                if self.config.evolution.proba_perturber_corps > 0.0
                    && (self.config.terrain.actif
                        || self.config.flore.actif
                        || self.config.social.actif)
                {
                    let mut gen_morph =
                        rng::deriver(self.config.graine ^ 0x4D4F_5250, self.prochain_id);
                    mutation::muter_morphologie(
                        &mut genome,
                        fondateur_ref,
                        ilot_ref,
                        &mut gen_morph,
                    );
                }
                if let Some(terrain) = &self.terrain
                    && terrain.vie_aquatique()
                    && !terrain.est_praticable_pour(pos_a, genome.aquatique)
                {
                    if terrain.est_dans_l_eau(pos_a) {
                        genome.aquatique =
                            genome.aquatique.max(self.config.terrain.seuil_terrestre);
                    } else {
                        genome.aquatique =
                            genome.aquatique.min(self.config.terrain.seuil_aquatique);
                    }
                }
                let prix = energie_initiale
                    + genome.energie_corps(&self.config.creatures)
                    + cout_reproduction;
                let part_b = Energie(
                    ((prix.milliemes() as f64) * f64::from(repro.part_cout_parent_b)).round()
                        as i64,
                )
                .clamp(Energie::ZERO, prix);
                let part_a = prix - part_b;
                if self.creatures[i].energie <= part_a
                    || self.creatures[i].energie - part_a < reserve_gardee
                    || self.creatures[j].energie <= part_b
                    || self.creatures[j].energie - part_b < reserve_gardee
                {
                    continue;
                }
                let croissance = &self.config.croissance;
                let facteur_naissance = croissance.facteur(0.0);
                let rayon_naissance = if croissance.active() {
                    genome.rayon * facteur_naissance
                } else {
                    genome.rayon
                };
                let position =
                    self.derriere_pour(&self.creatures[i], rayon_naissance, genome.aquatique);
                let orientation = self.creatures[i].corps.orientation;
                let parent_id = self.creatures[i].id;
                let generation = self.creatures[i]
                    .generation
                    .max(self.creatures[j].generation)
                    + 1;
                let cout_cerveau = self.prix_cerveau(&genome);
                let id = self.nouvel_identifiant();
                let mut petit = Creature::depuis_genome_complet_v2(
                    id,
                    position,
                    orientation,
                    genome,
                    false,
                    &self.config.creatures,
                    &self.config.predation,
                    &self.config.vie_interieure,
                    &self.config.social,
                    &self.config.niche,
                    &self.config.culture,
                    &self.config.memoire_sociale,
                    &self.config.outils,
                    &self.config.memoire_rapide,
                    &self.config.objets_physiques,
                    generateur,
                )
                .expect("un croisement NEAT muté garde le génome valide");
                petit.origine = OrigineCreature::Reproduction;
                petit.parent = Some(parent_id);
                petit.generation = generation;
                petit.fondateur = fondateur_ref;
                petit.ilot_origine = ilot_ref;
                petit.cout_cerveau = cout_cerveau;
                if self.config.croissance.active() {
                    petit.prendre_taille(facteur_naissance);
                    petit.en_croissance = true;
                }
                debug_assert_eq!(part_a + part_b, petit.energie_totale() + cout_reproduction);
                {
                    let pa = &mut self.creatures[i];
                    pa.energie -= part_a;
                    pa.bilan.donne_aux_petits += part_a;
                    pa.descendants += 1;
                }
                {
                    let pb = &mut self.creatures[j];
                    pb.energie -= part_b;
                    pb.bilan.donne_aux_petits += part_b;
                    pb.descendants += 1;
                }
                utilises[i] = true;
                utilises[j] = true;
                self.reservoir += cout_reproduction;
                self.cumuls.naissances += 1;
                self.inscrire(petit);
                if repro.repli_asexue_seuil_pop > 0
                    && let Some(dernier) = self.creatures.last()
                {
                    *effectifs_especes.entry(dernier.espece_id).or_insert(0) += 1;
                }
            } else if repro.repli_asexue_seuil_pop > 0
                && effectifs_especes
                    .get(&self.creatures[i].espece_id)
                    .copied()
                    .unwrap_or(1)
                    <= repro.repli_asexue_seuil_pop
                && self.creatures[i].generateur.random::<f32>() < repro.proba_repli_asexue
            {
                // Repli asexué facultatif pour un fondateur ou une espèce rare isolée.
                let mut generateur = rng::deriver(self.config.graine, self.prochain_id);
                let mut genome = self.creatures[i].genome.clone();
                mutation::muter_tout_v2(
                    &mut genome,
                    &self.config.evolution,
                    &self.config.predation,
                    &self.config.vie_interieure,
                    &self.config.climat,
                    &self.config.flore,
                    &self.config.social,
                    &self.config.niche,
                    &self.config.culture,
                    &self.config.memoire_sociale,
                    &self.config.outils,
                    &self.config.memoire_rapide,
                    &self.config.objets_physiques,
                    &mut generateur,
                );
                mutation::muter_aquatique(&mut genome, &self.config.terrain, &mut generateur);
                mutation::muter_vol(&mut genome, &self.config.vol, &mut generateur);
                mutation::muter_cognition(&mut genome, &self.config.cognition, &mut generateur);
                mutation::muter_ecologie(&mut genome, &self.config.ecologie, &mut generateur);
                if self.config.evolution.proba_perturber_corps > 0.0
                    && (self.config.terrain.actif
                        || self.config.flore.actif
                        || self.config.social.actif)
                {
                    let mut gen_morph =
                        rng::deriver(self.config.graine ^ 0x4D4F_5250, self.prochain_id);
                    mutation::muter_morphologie(
                        &mut genome,
                        self.creatures[i].fondateur,
                        self.creatures[i].ilot_origine,
                        &mut gen_morph,
                    );
                }
                if let Some(terrain) = &self.terrain
                    && terrain.vie_aquatique()
                    && !terrain.est_praticable_pour(pos_a, genome.aquatique)
                {
                    if terrain.est_dans_l_eau(pos_a) {
                        genome.aquatique =
                            genome.aquatique.max(self.config.terrain.seuil_terrestre);
                    } else {
                        genome.aquatique =
                            genome.aquatique.min(self.config.terrain.seuil_aquatique);
                    }
                }
                let prix = energie_initiale
                    + genome.energie_corps(&self.config.creatures)
                    + cout_reproduction;
                if self.creatures[i].energie <= prix
                    || self.creatures[i].energie - prix < reserve_gardee
                {
                    continue;
                }
                let croissance = &self.config.croissance;
                let facteur_naissance = croissance.facteur(0.0);
                let rayon_naissance = if croissance.active() {
                    genome.rayon * facteur_naissance
                } else {
                    genome.rayon
                };
                let position =
                    self.derriere_pour(&self.creatures[i], rayon_naissance, genome.aquatique);
                let orientation = self.creatures[i].corps.orientation;
                let (parent_id, generation, fondateur, ilot_origine) = (
                    self.creatures[i].id,
                    self.creatures[i].generation + 1,
                    self.creatures[i].fondateur,
                    self.creatures[i].ilot_origine,
                );
                let cout_cerveau = self.prix_cerveau(&genome);
                let id = self.nouvel_identifiant();
                let mut petit = Creature::depuis_genome_complet_v2(
                    id,
                    position,
                    orientation,
                    genome,
                    false,
                    &self.config.creatures,
                    &self.config.predation,
                    &self.config.vie_interieure,
                    &self.config.social,
                    &self.config.niche,
                    &self.config.culture,
                    &self.config.memoire_sociale,
                    &self.config.outils,
                    &self.config.memoire_rapide,
                    &self.config.objets_physiques,
                    generateur,
                )
                .expect("une mutation garde le génome valide");
                petit.origine = OrigineCreature::Reproduction;
                petit.parent = Some(parent_id);
                petit.generation = generation;
                petit.fondateur = fondateur;
                petit.ilot_origine = ilot_origine;
                petit.cout_cerveau = cout_cerveau;
                if self.config.croissance.active() {
                    petit.prendre_taille(facteur_naissance);
                    petit.en_croissance = true;
                }
                let parent = &mut self.creatures[i];
                parent.energie -= petit.energie_totale() + cout_reproduction;
                parent.bilan.donne_aux_petits += petit.energie_totale() + cout_reproduction;
                parent.descendants += 1;
                utilises[i] = true;
                self.reservoir += cout_reproduction;
                self.cumuls.naissances += 1;
                self.inscrire(petit);
                if let Some(dernier) = self.creatures.last() {
                    *effectifs_especes.entry(dernier.espece_id).or_insert(0) += 1;
                }
            }
        }
        self.tampon_voisins_rangs = voisins;
    }

    /// 14. Plancher (évolution active) : tant que la population est sous
    ///     `population_min` et que le réservoir le permet, une créature naît
    ///     par réensemencement, à une place tirée au hasard. Son génome est
    ///     tiré dans l'archive (générateur du monde) parmi les génomes
    ///     permis, sinon c'est le génome de départ ; il n'est pas muté.
    ///     Génomes permis (Etape-5b §2.2) : les herbivores, et les autres
    ///     classes seulement avant `plancher_predateurs_jusqu_a` ; le
    ///     plancher ne fabrique donc pas de prédateurs. Chaque
    ///     réensemencement est compté, avec sa classe.
    pub(super) fn plancher(&mut self) {
        let population_min = self.config.evolution.population_min as usize;
        if self.creatures.len() >= population_min {
            return;
        }
        let temps = self.nombre_de_pas as f64 * f64::from(self.config.pas_de_temps);
        let predateurs_permis =
            temps < f64::from(self.config.evolution.plancher_predateurs_jusqu_a);
        // Rangs des génomes permis de l'archive (elle ne change pas pendant
        // le plancher : personne ne meurt).
        let permis: Vec<usize> = (0..self.archive.len())
            .filter(|&i| predateurs_permis || self.archive[i].genome.classe() == Classe::Herbivore)
            .collect();
        while self.creatures.len() < population_min {
            let genome = if permis.is_empty() {
                Genome::depart(&self.config.creatures, &mut self.generateur)
            } else {
                let rang = self.generateur.random_range(0..permis.len() as u32) as usize;
                self.archive[permis[rang]].genome.clone()
            };
            let classe = genome.classe();
            let c = &self.config.creatures;
            let cout = Energie::depuis_unites(c.energie_initiale) + genome.energie_corps(c);
            if self.reservoir < cout {
                break;
            }
            let position = self.position_de_corps_au_hasard(genome.rayon);
            let orientation = self.generateur.random::<f32>() * TAU;
            let ajoutee = self.ajouter_creature(
                position,
                orientation,
                genome,
                false,
                OrigineCreature::Reensemencement,
            );
            debug_assert!(ajoutee, "réservoir vérifié juste avant");
            self.cumuls.reensemencements += 1;
            self.cumuls.reensemencements_par_classe[classe.rang()] += 1;
        }
    }

    /// 14 bis. **Plancher des carnivores** (choix B du 2026-12-08) : tant
    /// que le temps simulé est sous `plancher_predateurs_jusqu_a` et qu'il y
    /// a moins de `carnivores_min` carnivores vivants, un carnivore naît par
    /// réensemencement, si le réservoir le permet. Son génome est tiré parmi
    /// les carnivores de l'archive, sinon parmi ceux de la population de
    /// départ ; s'il n'y en a aucun, rien ne naît. Sans effet (et sans aucun
    /// tirage) quand `carnivores_min` vaut 0.
    pub(super) fn plancher_carnivores(&mut self) {
        let c_min = self.config.evolution.carnivores_min as usize;
        let o_min = self.config.evolution.omnivores_min as usize;
        if c_min > 0 {
            self.plancher_classe(Classe::Carnivore, c_min);
        }
        if o_min > 0 {
            self.plancher_classe(Classe::Omnivore, o_min);
        }
    }

    pub(super) fn plancher_classe(&mut self, classe: Classe, minimum: usize) {
        let e = &self.config.evolution;
        if minimum == 0 {
            return;
        }
        let temps = self.nombre_de_pas as f64 * f64::from(self.config.pas_de_temps);
        if temps >= f64::from(e.plancher_predateurs_jusqu_a) {
            return;
        }
        let meme_classe = |g: &Genome| g.classe() == classe;
        let mut vivants = self
            .creatures
            .iter()
            .filter(|c| meme_classe(&c.genome))
            .count();
        if vivants >= minimum {
            return;
        }
        let partager = e.lignee_partagee_depart;
        let candidats: Vec<(Genome, Option<Identifiant>)> = {
            let de_l_archive: Vec<(Genome, Option<Identifiant>)> = self
                .archive
                .iter()
                .filter(|a| meme_classe(&a.genome))
                .map(|a| {
                    (
                        a.genome.clone(),
                        if partager { Some(a.fondateur) } else { None },
                    )
                })
                .collect();
            if de_l_archive.is_empty() {
                self.genomes_depart
                    .iter()
                    .filter(|(g, _)| meme_classe(g))
                    .map(|(g, f)| (g.clone(), if partager { *f } else { None }))
                    .collect()
            } else {
                de_l_archive
            }
        };
        if candidats.is_empty() {
            return;
        }
        while vivants < minimum {
            let rang = self.generateur.random_range(0..candidats.len() as u32) as usize;
            let (genome, fondateur) = candidats[rang].clone();
            let c = &self.config.creatures;
            let cout = Energie::depuis_unites(c.energie_initiale) + genome.energie_corps(c);
            if self.reservoir < cout {
                break;
            }
            let position = self.position_de_corps_au_hasard(genome.rayon);
            let orientation = self.generateur.random::<f32>() * TAU;
            let ajoutee = self
                .ajouter_creature_avec_fondateur(
                    position,
                    orientation,
                    genome,
                    false,
                    OrigineCreature::Reensemencement,
                    fondateur,
                )
                .is_some();
            debug_assert!(ajoutee, "réservoir vérifié juste avant");
            self.cumuls.reensemencements += 1;
            self.cumuls.reensemencements_par_classe[classe.rang()] += 1;
            vivants += 1;
        }
    }

    // --- Fonctions internes ------------------------------------------------

    /// Range un génome dans l'archive, à sa place (descendants décroissants,
    /// puis identifiant croissant), et ne garde que les `TAILLE_ARCHIVE`
    /// premiers.
    pub(super) fn archiver(&mut self, entree: EntreeArchive) {
        let cle = |a: &EntreeArchive| (std::cmp::Reverse(a.descendants), a.id);
        let rang = self.archive.partition_point(|a| cle(a) < cle(&entree));
        if rang < TAILLE_ARCHIVE {
            self.archive.insert(rang, entree);
            self.archive.truncate(TAILLE_ARCHIVE);
        }
    }

    /// Prix du cerveau d'un génome, par seconde : 0 si l'évolution est
    /// inactive.
    pub(super) fn prix_cerveau(&self, genome: &Genome) -> f32 {
        let e = &self.config.evolution;
        if e.actif {
            genome.cout_cerveau(e.cout_neurone, e.cout_cable)
        } else {
            0.0
        }
    }

    /// Place d'un petit de rayon `rayon` et de gène `aquatique` : juste derrière
    /// son parent, ramenée dans le monde et dans son milieu praticable.
    pub(super) fn derriere_pour(&self, parent: &Creature, rayon: f32, aquatique: f32) -> Vec2 {
        let recul = Vec2::depuis_angle(parent.corps.orientation) * (parent.corps.rayon + rayon);
        let p = parent.corps.position - recul;
        let candidat = Vec2::new(
            p.x.clamp(rayon, self.config.largeur - rayon),
            p.y.clamp(rayon, self.config.hauteur - rayon),
        );
        if let Some(terrain) = &self.terrain
            && !terrain.est_praticable_pour(candidat, aquatique)
        {
            return parent.corps.position;
        }
        candidat
    }

    /// Inscrit une créature qui vient de naître : journal, liste, cumuls.
    pub(super) fn inscrire(&mut self, mut creature: Creature) {
        if self.config.reproduction.actif {
            creature.espece_id = self.registre_especes.assigner(
                &creature.genome,
                &self.config.reproduction,
                self.nombre_de_pas,
            );
        }
        creature.initialiser_ctrnn(self.config.pas_de_temps);
        creature.bilan.pas_naissance = self.nombre_de_pas;
        creature.bilan.energie_naissance = creature.energie;
        self.noter(|| Evenement::Naissance(DescriptionCreature::de(&creature)));
        self.creatures.push(creature);
        self.grille_corps_a_jour = false;
        self.cumuls.nees += 1;
    }

    /// Crée une créature depuis un génome valide, si le réservoir contient
    /// son énergie initiale et celle de son corps ; renvoie `false` sinon.
    /// La créature est un fondateur (génération 0, sans parent).
    /// Place les créatures de départ : `nombre` clones de chaque génome,
    /// dans l'ordre, à des positions et orientations tirées au hasard.
    /// S'arrête dès que le réservoir ne suffit plus.
    pub(super) fn placer_clones(&mut self, population: &[(Genome, u32)], hasard: bool) {
        let partager = self.config.evolution.lignee_partagee_depart;
        for (rang, (genome, nombre)) in population.iter().enumerate() {
            let mut fondateur_groupe: Option<Identifiant> = None;
            for _ in 0..*nombre {
                let position =
                    self.position_de_corps_au_hasard_pour(genome.rayon, genome.aquatique);
                let orientation = self.generateur.random::<f32>() * TAU;
                let Some(id) = self.ajouter_creature_avec_fondateur(
                    position,
                    orientation,
                    genome.clone(),
                    hasard,
                    OrigineCreature::Depart,
                    if partager { fondateur_groupe } else { None },
                ) else {
                    return; // réservoir insuffisant
                };
                if partager && fondateur_groupe.is_none() {
                    fondateur_groupe = Some(id);
                    if let Some(entree) = self.genomes_depart.get_mut(rang) {
                        entree.1 = Some(id);
                    }
                }
            }
        }
    }

    pub(super) fn ajouter_creature(
        &mut self,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        origine: OrigineCreature,
    ) -> bool {
        self.ajouter_creature_avec_fondateur(position, orientation, genome, hasard, origine, None)
            .is_some()
    }

    pub(super) fn ajouter_creature_avec_fondateur(
        &mut self,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        origine: OrigineCreature,
        fondateur: Option<Identifiant>,
    ) -> Option<Identifiant> {
        let c = &self.config.creatures;
        let cout = Energie::depuis_unites(c.energie_initiale) + genome.energie_corps(c);
        if self.reservoir < cout {
            return None;
        }
        let id = self.nouvel_identifiant();
        let cout_cerveau = self.prix_cerveau(&genome);
        let mut creature = Creature::depuis_genome_complet_v2(
            id,
            position,
            orientation,
            genome,
            hasard,
            &self.config.creatures,
            &self.config.predation,
            &self.config.vie_interieure,
            &self.config.social,
            &self.config.niche,
            &self.config.culture,
            &self.config.memoire_sociale,
            &self.config.outils,
            &self.config.memoire_rapide,
            &self.config.objets_physiques,
            rng::deriver(self.config.graine, id),
        )
        .expect("génome validé avant la création de la créature");
        creature.origine = origine;
        if let Some(f) = fondateur {
            creature.fondateur = f;
        }
        creature.cout_cerveau = cout_cerveau;
        self.reservoir -= creature.energie_totale();
        self.inscrire(creature);
        Some(id)
    }
}
