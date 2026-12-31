//! Écologie, repousse, flore évolutive, repas, morsures, dépenses, morts et compactage.

use super::*;

impl Monde {
    /// 1 bis. Écologie 10c : évaporation/dépôt des traces olfactives et dérive +
    ///        micro-récolte des essaims d'insectes/plancton (conservation stricte).
    pub(super) fn mettre_a_jour_ecologie(&mut self, dt: f32) {
        if let Some(odeurs) = &mut self.odeurs {
            odeurs.evaporer(dt, self.config.ecologie.duree_odeur);
            let depot = (0.35 * dt).min(0.25);
            for c in &self.creatures {
                if c.morte {
                    continue;
                }
                match c.genome.classe() {
                    Classe::Carnivore => odeurs.deposer_danger(c.corps.position, depot),
                    Classe::Herbivore => {
                        odeurs.deposer_proie(c.corps.position, depot);
                        if c.peur > 0.5 {
                            odeurs.deposer_danger(c.corps.position, depot * 0.5);
                        }
                    }
                    Classe::Omnivore => odeurs.deposer_proie(c.corps.position, depot * 0.6),
                }
            }
            for g in &self.granules {
                if !g.retiree && g.origine == OrigineGranule::Carcasse {
                    odeurs.deposer_proie(g.position, depot * 1.2);
                }
            }
            if self.config.ecologie.niche_omnivore {
                for ess in &self.essaims {
                    odeurs.deposer_proie(ess.position, depot * 0.8);
                }
            }
        }
        if !self.essaims.is_empty() {
            let l = self.config.largeur;
            let h = self.config.hauteur;
            let pas = self.nombre_de_pas;
            for (rang, ess) in self.essaims.iter_mut().enumerate() {
                ess.avancer(dt, l, h, pas, rang);
            }
            let r_ess = self.config.ecologie.rayon_essaim;
            let r_ess2 = r_ess * r_ess;
            let niche_omni = self.config.ecologie.niche_omnivore;
            let gain_pas = Energie::depuis_unites(self.config.ecologie.energie_essaim_par_s * dt);
            if gain_pas > Energie::ZERO && self.reservoir > Energie::ZERO {
                let energie_max = self.energie_max_creature;
                for c in &mut self.creatures {
                    if c.morte || c.energie >= energie_max || self.reservoir <= Energie::ZERO {
                        continue;
                    }
                    let gain_creature = if niche_omni {
                        if c.genome.classe() != Classe::Omnivore {
                            continue;
                        }
                        let f = crate::ecologie::ConfigEcologie::facteur_niche_omnivore(
                            c.genome.regime,
                        );
                        gain_pas.part(f)
                    } else {
                        gain_pas
                    };
                    if gain_creature == Energie::ZERO {
                        continue;
                    }
                    let pos = c.corps.position;
                    let touche = self
                        .essaims
                        .iter()
                        .any(|e| (e.position - pos).norme_carre() <= r_ess2);
                    if touche {
                        let place = (energie_max - c.energie).max(Energie::ZERO);
                        let pris = gain_creature.min(place).min(self.reservoir);
                        if pris > Energie::ZERO {
                            self.reservoir -= pris;
                            c.energie += pris;
                            c.energie_mangee += pris;
                        }
                    }
                }
            }
        }
    }

    /// 1. Repousse : l'accumulateur reçoit `debit × dt` (modulé par la saison
    ///    asymétrique si configurée) ; une granule naît par unité accumulée,
    ///    tant que le réservoir le permet.
    pub(super) fn repousse(&mut self, dt: f32) {
        if let Some(sol) = &mut self.sol_vivant {
            sol.regenerer(dt, self.config.flore.temps_regeneration_sol);
        }
        if self.config.flore.defense_adaptative
            && let Some(fd) = &mut self.flore_dynamique
        {
            fd.evoluer_pas(dt, self.config.flore.temps_relachement_flore);
        }
        if self.config.flore.actif && self.config.flore.flore_evolutive {
            self.faner_vieilles_baies_toxiques();
            self.disperser_graines_endozoochorie();
        }
        let debit = if self.config.climat.amplitude_saison_debit > 0.0
            && self.config.periode_saison_nourriture > 0.0
        {
            self.config.debit_nourriture * self.facteur_saison_debit()
        } else {
            self.config.debit_nourriture
        };
        self.accumulateur_repousse += debit * dt;
        while self.accumulateur_repousse >= 1.0 {
            // Réservoir insuffisant, ou aucune place trouvée : on plafonne
            // l'accumulateur à 1 pour éviter une rafale de repousse plus tard.
            if !self.reservoir_permet_une_granule()
                || !self.placer_granule(OrigineGranule::Repousse)
            {
                self.accumulateur_repousse = self.accumulateur_repousse.min(1.0);
                return;
            }
            self.accumulateur_repousse -= 1.0;
        }
    }

    /// Fait faner les vieilles baies toxiques non mangées (> 120 s simulées)
    /// pour renvoyer leur énergie au réservoir et empêcher qu'elles ne
    /// monopolisent le budget énergétique du monde.
    pub(super) fn faner_vieilles_baies_toxiques(&mut self) {
        let age_max_pas = (120.0 / self.config.pas_de_temps).round().max(1.0) as u32;
        let mut a_retirer: Vec<usize> = Vec::new();
        for rang in 0..self.granules.len() {
            if self.granules[rang].retiree
                || self.granules[rang].origine == OrigineGranule::Carcasse
            {
                continue;
            }
            let esp = self.granules[rang].espece;
            if self.espece_est_toxique(esp) {
                self.granules[rang].age += 1;
                if self.granules[rang].age >= age_max_pas {
                    a_retirer.push(rang);
                }
            }
        }
        for rang in a_retirer {
            let e = self.marquer_granule_retiree(rang);
            self.reservoir += e;
        }
    }

    /// Niveau 2 (endozoochorie) : les créatures ayant mangé un fruit riche
    /// sèment sa graine quelques secondes plus tard là où elles se trouvent,
    /// financée par le réservoir (conservation exacte de l'énergie).
    pub(super) fn disperser_graines_endozoochorie(&mut self) {
        let mut a_semer: Vec<(Vec2, u8)> = Vec::new();
        for c in &mut self.creatures {
            if c.morte {
                continue;
            }
            if let Some((espece, restants)) = c.graine_transportee {
                if restants <= 1 {
                    c.graine_transportee = None;
                    a_semer.push((c.corps.position, espece));
                } else {
                    c.graine_transportee = Some((espece, restants - 1));
                }
            }
        }
        for (centre, espece) in a_semer {
            if !self.reservoir_permet_une_granule() {
                break;
            }
            let Some(pos) = self.place_dans_disque(centre, 4.0) else {
                continue;
            };
            if let Some(terrain) = &self.terrain
                && !terrain.granule_autorisee(pos)
            {
                continue;
            }
            let facteur = self.facteur_energie_espece(espece);
            let e_cible = Energie::depuis_unites(self.config.energie_par_granule * facteur);
            let (esp_final, energie) = if self.reservoir >= e_cible {
                (espece, e_cible)
            } else {
                (0, self.energie_par_granule)
            };
            self.reservoir -= energie;
            self.creer_granule_complete(pos, OrigineGranule::Repousse, esp_final, energie);
            if esp_final > 0
                && self.generateur.random::<f32>() < self.config.flore.proba_mutation_flore
                && let Some(fd) = &mut self.flore_dynamique
            {
                fd.muter_espece(esp_final, &mut self.generateur);
            }
        }
    }

    /// 9. Repas : créatures par identifiant croissant ; chacune mange,
    ///    par identifiant croissant, les granules dont le centre est dans le
    ///    rayon de capture d'une de ses bouches, tant que sa réserve est
    ///    sous `energie_max`. Une granule mangée est aussitôt marquée et
    ///    sortie de la grille : personne d'autre ne peut la manger.
    pub(super) fn repas(&mut self) {
        let capture = self.config.rayon_granule + MARGE_CAPTURE_BOUCHE;
        let niche_actif = self.config.niche.actif;
        let energie_transport_max = if niche_actif {
            Energie::depuis_unites(self.config.niche.energie_transport_max)
        } else {
            Energie::ZERO
        };
        let delai_transport_pas = if niche_actif {
            (self.config.niche.delai_transport / self.config.pas_de_temps)
                .round()
                .max(1.0) as u16
        } else {
            0
        };
        let mut voisins = std::mem::take(&mut self.tampon_voisins);
        for i in 0..self.creatures.len() {
            let veut_saisir = niche_actif
                && self.creatures[i].cooldown_niche == 0
                && self.creatures[i].energie_transportee < energie_transport_max
                && self.creatures[i].action_niche >= SEUIL_TRANSPORT
                && self.creatures[i].action_niche < SEUIL_CONSTRUIRE_NID;
            if self.creatures[i].energie >= self.energie_max_creature && !veut_saisir {
                continue;
            }
            if self.config.vol.actif
                && self.creatures[i].hauteur_vol > crate::vol::HAUTEUR_CONTACT_VOL
            {
                continue;
            }
            let nombre_bouches = self.creatures[i].plan.nombre(TypeOrgane::Bouche);
            for numero_bouche in 0..nombre_bouches {
                let peut_saisir_maintenant = niche_actif
                    && self.creatures[i].cooldown_niche == 0
                    && self.creatures[i].energie_transportee < energie_transport_max
                    && self.creatures[i].action_niche >= SEUIL_TRANSPORT
                    && self.creatures[i].action_niche < SEUIL_CONSTRUIRE_NID;
                if self.creatures[i].energie >= self.energie_max_creature && !peut_saisir_maintenant
                {
                    break;
                }
                let bouche = {
                    let c = &self.creatures[i];
                    let organe = c
                        .plan
                        .organes_de_type(TypeOrgane::Bouche)
                        .nth(numero_bouche)
                        .expect("bouche comptée");
                    c.vers_monde(organe.position)
                };
                self.grille_granules
                    .voisins_dans(bouche, capture, &mut voisins);
                for &id in &voisins {
                    let peut_saisir = niche_actif
                        && self.creatures[i].cooldown_niche == 0
                        && self.creatures[i].energie_transportee < energie_transport_max
                        && self.creatures[i].action_niche >= SEUIL_TRANSPORT
                        && self.creatures[i].action_niche < SEUIL_CONSTRUIRE_NID;
                    if self.creatures[i].energie >= self.energie_max_creature && !peut_saisir {
                        break;
                    }
                    let Some(rang) = self.rang_granule(id) else {
                        continue;
                    };
                    if (self.granules[rang].position - bouche).norme_carre() > capture * capture {
                        continue; // le disque touche, mais le centre est hors de portée
                    }
                    // Niche aquatique protégée (étape 9b) : les oiseaux ne broutent pas les algues
                    // immergées, réservées aux poissons et amphibiens non volants.
                    if self.config.vol.actif
                        && self.config.vol.peut_voler(self.creatures[i].genome.vol)
                        && self
                            .terrain
                            .as_ref()
                            .is_some_and(|t| t.est_dans_l_eau(self.granules[rang].position))
                    {
                        continue;
                    }
                    // Étape 12b : protection des caches stockées dans un nid solide d'une autre espèce.
                    if niche_actif
                        && self.config.niche.protection_caches_nid
                        && !self.nids.is_empty()
                    {
                        let pos_g = self.granules[rang].position;
                        let esp_c = self.creatures[i].espece_id;
                        let fond_c = self.creatures[i].fondateur;
                        let e_max_n = self.config.niche.energie_nid_max;
                        let protegee_par_autre = self.nids.iter().any(|nid| {
                            nid.integrite(e_max_n) >= 0.25
                                && (nid.position - pos_g).norme() < nid.rayon
                                && !nid.est_allie(esp_c, fond_c)
                        });
                        if protegee_par_autre {
                            continue;
                        }
                    }
                    // Étape 12 : saisie pour transport/stockage en poche (conservation exacte).
                    if peut_saisir {
                        let pos_g = self.granules[rang].position;
                        let espece_g = self.granules[rang].espece;
                        let e_g = self.marquer_granule_retiree(rang);
                        self.creatures[i].energie_transportee += e_g;
                        self.creatures[i].espece_transportee = espece_g;
                        self.creatures[i].cooldown_niche = delai_transport_pas;
                        self.noter_pillage_nid_si_applicable(i, pos_g);
                        continue;
                    }
                    // Niche omnivore protégée (fruits à coque / noix) : quand `niche_omnivore`
                    // est actif, seuls les omnivores munis d'une mâchoire peuvent briser et
                    // consommer les fruits riches (`espece_fruit`), évitant que les herbivores
                    // purs ne les détruisent par compétition d'exploitation.
                    if self.config.ecologie.actif
                        && self.config.ecologie.niche_omnivore
                        && self.config.flore.actif
                        && self.granules[rang].origine != OrigineGranule::Carcasse
                        && self.espece_est_fruit(self.granules[rang].espece)
                        && self.creatures[i].genome.classe() != Classe::Omnivore
                    {
                        continue;
                    }
                    let (creature_id, energie_granule) =
                        (self.creatures[i].id, self.granules[rang].energie);
                    self.noter(|| Evenement::Repas {
                        creature: creature_id,
                        granule: id,
                        energie: energie_granule,
                    });
                    let carcasse = self.granules[rang].origine == OrigineGranule::Carcasse;
                    let pos_granule = self.granules[rang].position;
                    let espece_granule = self.granules[rang].espece;
                    let age_granule = self.granules[rang].age;
                    let mut energie = self.marquer_granule_retiree(rang);
                    self.noter_pillage_nid_si_applicable(i, pos_granule);
                    if !carcasse {
                        if let Some(sol) = &mut self.sol_vivant {
                            sol.brouter(
                                pos_granule,
                                self.config.largeur,
                                self.config.hauteur,
                                self.config.flore.epuisement_paturage,
                            );
                        }
                        if self.config.flore.defense_adaptative
                            && let Some(fd) = &mut self.flore_dynamique
                        {
                            fd.noter_repas(espece_granule, self.config.flore.vitesse_defense_flore);
                        }
                    }
                    let toxique = !carcasse && self.espece_est_toxique(espece_granule);
                    if toxique {
                        // Baie toxique (étape 8b.3a) : l'énergie de la baie
                        // retourne au réservoir, et la toxine retire de
                        // l'énergie à la créature au prorata de sa part
                        // herbivore `(1 - regime)`, renvoyée aussi au réservoir
                        // (conservation exacte de l'énergie).
                        self.reservoir += energie;
                        let regime = self.creatures[i].genome.regime;
                        let degats = self.config.flore.cout_toxine * (1.0 - regime).clamp(0.0, 1.0);
                        let perte = self.creatures[i]
                            .energie
                            .min(Energie::depuis_unites(degats));
                        self.creatures[i].energie -= perte;
                        self.reservoir += perte;
                        let declin = self.config.flore.declin_memoire;
                        let vie_active = self.config.vie_interieure.actif;
                        let creature = &mut self.creatures[i];
                        if vie_active && degats > 0.0 {
                            creature.peur = 1.0;
                        }
                        if self.config.cognition.neuromodulation_synaptique_active()
                            || self.config.memoire_rapide.actif
                        {
                            creature.neuromodulateur = (creature.neuromodulateur - 0.85).max(-1.0);
                        }
                        creature.memoire_delta.apprendre_repas(
                            espece_granule,
                            -1.0,
                            creature.genome.plasticite_delta,
                            declin,
                        );
                        creature.granules_mangees += 1;
                        self.cumuls.granules_mangees += 1;
                        self.cumuls.repas_baies_toxiques += 1;
                        if self.config.cognition.actif {
                            self.propager_apprentissage_social(i, espece_granule, -1.0);
                        }
                        continue;
                    }
                    if self.config.predation.actif {
                        // Digestion (étape 5b) : `energie × (1 − regime)` est
                        // assimilée, le reste va au réservoir. Une carcasse,
                        // avec les charognes, se digère aussi comme de la
                        // viande pour la part carnivore du régime, pondérée
                        // par sa fraîcheur si le pourrissement est actif.
                        let p = &self.config.predation;
                        let regime = self.creatures[i].genome.regime;
                        let mut fraction = p.rendement_granule(regime, carcasse);
                        if self.config.ecologie.actif
                            && self.config.ecologie.niche_omnivore
                            && self.creatures[i].genome.classe() == Classe::Omnivore
                        {
                            let f_omni =
                                crate::ecologie::ConfigEcologie::facteur_niche_omnivore(regime);
                            if carcasse {
                                fraction = (fraction + 0.50 * f_omni * p.rendement_predation)
                                    .min(p.rendement_predation);
                            } else if self.config.flore.actif
                                && self.espece_est_fruit(espece_granule)
                            {
                                fraction = (fraction + 0.75 * f_omni).min(1.0);
                            }
                        }
                        if carcasse && p.duree_carcasse > 0.0 {
                            fraction *=
                                p.fraicheur_carcasse(age_granule as f32 * self.config.pas_de_temps);
                        }
                        let assimilee = energie.part(fraction);
                        self.reservoir += energie - assimilee;
                        energie = assimilee;
                    }
                    let flore_actif = self.config.flore.actif;
                    let est_fruit = self.espece_est_fruit(espece_granule);
                    let declin = self.config.flore.declin_memoire;
                    let delai_graine = if flore_actif
                        && est_fruit
                        && !carcasse
                        && self.config.flore.flore_evolutive
                        && self.config.flore.delai_endozoochorie > 0.0
                    {
                        Some(
                            (self.config.flore.delai_endozoochorie / self.config.pas_de_temps)
                                .round()
                                .clamp(1.0, f32::from(u16::MAX)) as u16,
                        )
                    } else {
                        None
                    };
                    let creature = &mut self.creatures[i];
                    creature.energie += energie;
                    creature.granules_mangees += 1;
                    creature.energie_mangee += energie;
                    if self.config.cognition.neuromodulation_synaptique_active()
                        || self.config.memoire_rapide.actif
                    {
                        let boost = if est_fruit { 1.0 } else { 0.55 };
                        creature.neuromodulateur = (creature.neuromodulateur + boost).min(1.0);
                    }
                    if let Some(pas_graine) = delai_graine
                        && creature.graine_transportee.is_none()
                    {
                        creature.graine_transportee = Some((espece_granule, pas_graine));
                    }
                    if carcasse {
                        creature.bilan.gagne_carcasses += energie;
                    } else {
                        creature.bilan.gagne_plantes += energie;
                        if flore_actif {
                            let valence = if est_fruit { 1.0 } else { 0.35 };
                            creature.memoire_delta.apprendre_repas(
                                espece_granule,
                                valence,
                                creature.genome.plasticite_delta,
                                declin,
                            );
                            if est_fruit {
                                self.cumuls.repas_fruits_riches += 1;
                                if self.config.cognition.actif {
                                    self.propager_apprentissage_social(i, espece_granule, 1.0);
                                }
                            }
                        }
                    }
                    self.cumuls.granules_mangees += 1;
                }
            }
        }
        self.tampon_voisins = voisins;
    }

    /// Apprentissage social DeltaNet (étape 10b) : les alliés proches
    /// (`rayon_apprentissage_social`, même classe) observent un congénère
    /// manger un fruit riche ou une baie toxique et mettent à jour faiblement
    /// leur propre `MemoireDelta`.
    pub(super) fn propager_apprentissage_social(
        &mut self,
        rang_mangeur: usize,
        espece_granule: u8,
        valence: f32,
    ) {
        let rayon = self.config.cognition.rayon_apprentissage_social;
        let taux = self.config.cognition.taux_apprentissage_social;
        if rayon <= 0.0 || taux <= 0.0 {
            return;
        }
        let pos = self.creatures[rang_mangeur].corps.position;
        let classe = self.creatures[rang_mangeur].genome.classe();
        let declin = self.config.flore.declin_memoire;
        let r_carre = rayon * rayon;
        let min_b = Vec2::new(pos.x - rayon, pos.y - rayon);
        let max_b = Vec2::new(pos.x + rayon, pos.y + rayon);
        let creatures = &mut self.creatures;
        let mut nb_appris = 0u64;
        self.grille_corps.parcourir_boite(min_b, max_b, |entree| {
            let r_idx = entree.rang;
            if r_idx == u32::MAX {
                return;
            }
            let k = r_idx as usize;
            if k == rang_mangeur || k >= creatures.len() {
                return;
            }
            let autre = &mut creatures[k];
            if autre.morte
                || autre.genome.plasticite_delta <= 0.0
                || autre.genome.classe() != classe
            {
                return;
            }
            let d = autre.corps.position - pos;
            if d.x * d.x + d.y * d.y <= r_carre {
                autre.memoire_delta.apprendre_repas(
                    espece_granule,
                    valence,
                    autre.genome.plasticite_delta * taux,
                    declin,
                );
                nb_appris += 1;
            }
        });
        self.cumuls.apprentissages_sociaux += nb_appris;
    }

    pub(super) fn morsures(&mut self, dt: f32) {
        // Les corps ont pu bouger pendant les collisions : grille à jour.
        if !self.grille_corps_a_jour {
            self.reconstruire_grille_corps();
        }
        let p = &self.config.predation;
        let portee = p.portee_machoire;
        let force = p.force_morsure;
        let energie_max = self.energie_max_creature;
        let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);
        for i in 0..self.creatures.len() {
            let mordeur = &self.creatures[i];
            let Some(machoire) = mordeur.genome.machoire else {
                continue;
            };
            if mordeur.morte {
                continue;
            }
            let point = mordeur.vers_monde(Vec2::new(mordeur.corps.rayon, 0.0));
            let (id_mordeur, rayon_mordeur, lignee_mordeur, classe_mordeur, hauteur_mordeur) = (
                mordeur.id,
                mordeur.corps.rayon,
                mordeur.fondateur,
                mordeur.genome.classe(),
                mordeur.hauteur_vol,
            );
            let fraction = self
                .config
                .predation
                .rendement_viande(mordeur.genome.regime);
            let (facteur_elan, autorise_embuscade) = if self.config.predation.morsure_active {
                let poussee_avant = mordeur.commandes.iter().copied().fold(0.0f32, f32::max);
                if poussee_avant <= 0.0 {
                    (0.15, false)
                } else {
                    (0.15 + 0.85 * poussee_avant.clamp(0.0, 1.0), true)
                }
            } else {
                (1.0, true)
            };
            let force_morsure_base = force * machoire.taille * dt * facteur_elan;
            let prise = Energie::depuis_unites(force_morsure_base);
            // Corps dont le disque touche le disque de portée : candidats (rang direct).
            self.grille_corps
                .voisins_rangs_dans(point, portee, &mut voisins);
            for &(id, rang) in &voisins {
                if rang == u32::MAX {
                    continue; // une bille
                }
                let j = rang as usize;
                let victime = &self.creatures[j];
                if j == i
                    || victime.morte
                    || (self.config.vol.actif
                        && (hauteur_mordeur - victime.hauteur_vol).abs()
                            > crate::vol::HAUTEUR_CONTACT_VOL)
                    || !self.config.predation.peut_mordre(
                        rayon_mordeur,
                        lignee_mordeur,
                        classe_mordeur,
                        victime.corps.rayon,
                        victime.fondateur,
                        victime.genome.classe(),
                    )
                    || (victime.corps.position - point).norme() > victime.corps.rayon + portee
                {
                    continue;
                }
                // La morsure (réduite par la carapace, percée en meute, étape 8b.3b ;
                // amplifiée en embuscade si prédateur camouflé à l'affût, étape 10b).
                let facteur_embuscade = if autorise_embuscade
                    && self.config.cognition.actif
                    && self.creatures[i].genome.camouflage > 0.0
                {
                    self.config.cognition.facteur_embuscade(
                        self.creatures[i].genome.camouflage,
                        self.creatures[i].corps.vitesse.norme(),
                    )
                } else {
                    1.0
                };
                let mut allies_meute = 0u32;
                if self.config.social.actif && self.config.social.rayon_meute > 0.0 {
                    let r_meute = self.config.social.rayon_meute;
                    let pos_v = victime.corps.position;
                    let r_carre = r_meute * r_meute;
                    let min_b = Vec2::new(pos_v.x - r_meute, pos_v.y - r_meute);
                    let max_b = Vec2::new(pos_v.x + r_meute, pos_v.y + r_meute);
                    self.grille_corps.parcourir_boite(min_b, max_b, |entree| {
                        let r_idx = entree.rang;
                        if r_idx == u32::MAX {
                            return;
                        }
                        let k = r_idx as usize;
                        if k == i || k == j {
                            return;
                        }
                        let autre = &self.creatures[k];
                        if autre.morte
                            || autre.genome.machoire.is_none()
                            || autre.genome.classe() != classe_mordeur
                        {
                            return;
                        }
                        let d = autre.corps.position - pos_v;
                        if d.x * d.x + d.y * d.y <= r_carre {
                            allies_meute += 1;
                        }
                    });
                }
                let prise_base = if self.config.social.actif && victime.genome.carapace > 0.0 {
                    let facteur = self
                        .config
                        .social
                        .facteur_degats(victime.genome.carapace, allies_meute);
                    force_morsure_base * facteur * facteur_embuscade
                } else if facteur_embuscade > 1.0 {
                    force_morsure_base * facteur_embuscade
                } else {
                    prise.en_unites() as f32
                };
                let prise_effective = if self.config.niche.actif {
                    let mut mult_nid = 1.0f32;
                    // Protection de l'abri (surtout pour les juvéniles dans un nid allié).
                    if victime.abri_nid > 0.0 {
                        let prot = if victime.en_croissance {
                            self.config.niche.protection_juvenile_nid
                        } else {
                            self.config.niche.protection_adulte_nid
                        };
                        mult_nid *= (1.0 - prot * victime.abri_nid).clamp(0.1, 1.0);
                    }
                    // Bonus de défense territoriale si le mordeur défend son propre nid.
                    if self.creatures[i].abri_nid > 0.0 {
                        mult_nid *=
                            1.0 + self.config.niche.bonus_defense_nid * self.creatures[i].abri_nid;
                    }
                    if (mult_nid - 1.0).abs() > 1e-6 {
                        Energie::depuis_unites(prise_base * mult_nid)
                    } else if self.config.social.actif && victime.genome.carapace > 0.0
                        || facteur_embuscade > 1.0
                    {
                        Energie::depuis_unites(prise_base)
                    } else {
                        prise
                    }
                } else if self.config.social.actif && victime.genome.carapace > 0.0
                    || facteur_embuscade > 1.0
                {
                    Energie::depuis_unites(prise_base)
                } else {
                    prise
                };
                if facteur_embuscade > 1.0 {
                    self.cumuls.morsures_embuscade += 1;
                }
                if allies_meute > 0 {
                    self.cumuls.morsures_meute += 1;
                }
                let preleve = prise_effective.min(self.creatures[j].energie);
                self.creatures[j].energie -= preleve;
                self.creatures[j].bilan.perdu_morsures += preleve;
                if self.config.vie_interieure.actif {
                    self.creatures[j].peur = 1.0;
                }
                if self.config.cognition.neuromodulation_synaptique_active()
                    || self.config.memoire_rapide.actif
                {
                    self.creatures[i].neuromodulateur =
                        (self.creatures[i].neuromodulateur + 0.75).min(1.0);
                    self.creatures[j].neuromodulateur =
                        (self.creatures[j].neuromodulateur - 0.85).max(-1.0);
                }
                if self.config.memoire_sociale.actif {
                    let capacite = self.config.memoire_sociale.capacite;
                    let force_mem = self.creatures[j].genome.memoire_sociale;
                    if force_mem > 0.01 {
                        let pen = self.config.memoire_sociale.penalite_trahison * force_mem;
                        self.creatures[j].memoire_sociale.enregistrer_interaction(
                            id_mordeur,
                            -pen,
                            0.60 * force_mem,
                            capacite,
                        );
                    }
                    if self.config.memoire_sociale.kleptoparasitisme_actif {
                        let pos_v = self.creatures[j].corps.position;
                        let esp_v = self.creatures[j].espece_id;
                        let fond_v = self.creatures[j].fondateur;
                        let classe_v = self.creatures[j].genome.classe();
                        self.propager_trahison_temoins(
                            pos_v, id_mordeur, id, esp_v, fond_v, classe_v, 0.65,
                        );
                    }
                }
                if self.config.ecologie.actif {
                    let v_mordeur = self.creatures[i].genome.venin;
                    let v_victime = self.creatures[j].genome.venin;
                    let dose = self.config.ecologie.dose_venin_morsure;
                    if v_mordeur > 0.05 && dose > 0.0 {
                        self.creatures[j].empoisonnement =
                            (self.creatures[j].empoisonnement + dose * v_mordeur).min(1.0);
                    }
                    if v_victime > 0.10 && dose > 0.0 {
                        let contre = dose * self.config.ecologie.facteur_defense_venin * v_victime;
                        self.creatures[i].empoisonnement =
                            (self.creatures[i].empoisonnement + contre).min(1.0);
                    }
                }
                self.noter(|| Evenement::Morsure {
                    mordeur: id_mordeur,
                    victime: id,
                    energie: preleve,
                });
                let absorbee = self.absorber(i, preleve.part(fraction), energie_max);
                self.reservoir += preleve - absorbee;
                self.cumuls.morsures += 1;
                if self.creatures[j].energie > Energie::ZERO {
                    continue;
                }
                // Tuée : son corps est mangé avec le même rendement.
                let victime = &mut self.creatures[j];
                victime.morte = true;
                victime.tuee_par = Some(id_mordeur);
                let corps = victime.energie_corps;
                let assimilable = corps.part(fraction);
                let absorbee = self.absorber(i, assimilable, energie_max);
                self.reservoir += corps - assimilable;
                // Ce qui ne rentre pas reste dans le corps : carcasse.
                self.creatures[j].energie_corps = assimilable - absorbee;
                self.creatures[i].proies_tuees += 1;
                self.morts_en_attente = true;
            }
        }
        self.tampon_voisins_rangs = voisins;
    }

    /// Donne au mordeur `i` ce qu'il peut absorber de `energie` (sa réserve
    /// ne dépasse pas `energie_max`), et renvoie ce qu'il a pris.
    pub(super) fn absorber(&mut self, i: usize, energie: Energie, energie_max: Energie) -> Energie {
        let mordeur = &mut self.creatures[i];
        let place = (energie_max - mordeur.energie).max(Energie::ZERO);
        let absorbee = energie.min(place);
        mordeur.energie += absorbee;
        mordeur.energie_mangee += absorbee;
        mordeur.bilan.noter_proie(absorbee, self.nombre_de_pas);
        self.cumuls.energie_predation += absorbee;
        absorbee
    }

    /// 10. Dépenses :
    ///     `(cout_corps + cout_deplaceur × Σ force × commande + cout_yeux + cout_cerveau) × dt`,
    ///     prélevées au plus sur la réserve et versées au réservoir.
    ///     `cout_corps`, `cout_yeux` et `cout_cerveau` sont propres à chaque
    ///     créature (calculés depuis son génome) ; pour le corps fixe, ils
    ///     valent `cout_base`, `2 × cout_oeil` et 0 (le prix du cerveau ne
    ///     compte que si l'évolution est active ; ajouter 0 ne change pas le
    ///     résultat). Une créature dont la réserve tombe à zéro meurt.
    pub(super) fn depenses(&mut self, dt: f32) {
        let cout_deplaceur = self.config.creatures.cout_deplaceur;
        let vieillissement_actif = self.config.vieillissement.actif();
        let cout_proportionnel = self.config.croissance.cout_proportionnel;
        let cout_froid_nord = self.config.cout_froid_nord;
        let inv_hauteur = 1.0 / self.config.hauteur;
        let jour_actif = self.config.climat.duree_jour > 0.0;
        let (froid_nuit_effectif, cout_vision_nocturne) = if jour_actif {
            let lum = self.config.climat.lumiere(self.temps_simule());
            (
                self.config.climat.froid_nuit * (1.0 - lum),
                self.config.climat.cout_vision_nocturne,
            )
        } else {
            (0.0, 0.0)
        };
        for creature in &mut self.creatures {
            if creature.morte {
                // Tuée pendant les morsures (prédation) : rien à dépenser,
                // mais ce pas compte dans son âge, comme pour une mort de
                // faim (l'âge à la mort vaut toujours celui de la naissance
                // plus les pas écoulés jusqu'à la mort comprise).
                creature.age += 1;
                continue;
            }
            let poussee: f32 = creature
                .plan
                .organes_de_type(TypeOrgane::Deplaceur)
                .zip(&creature.commandes)
                .map(|(organe, &commande)| organe.force * commande)
                .sum();
            let mut facteur_depense = 1.0f32;
            let mut facteur_modifie = false;
            if cout_proportionnel && creature.en_croissance {
                facteur_depense *= creature.corps.rayon / creature.genome.rayon;
                facteur_modifie = true;
            }
            if vieillissement_actif {
                facteur_depense *= self
                    .config
                    .vieillissement
                    .facteur_metabolisme(creature.age as f32 * dt, creature.genome.rayon);
                facteur_modifie = true;
            }
            if self.config.memoire_sociale.actif {
                let red_allie = self.config.memoire_sociale.reduction_cout_allie_fiable;
                let surcout_trich = self.config.memoire_sociale.surcout_stress_tricheur;
                if red_allie > 0.0
                    && creature.reputation_proche > 0.25
                    && creature.familiarite_proche > 0.20
                {
                    facteur_depense *= (1.0
                        - red_allie * creature.reputation_proche.clamp(0.0, 1.0))
                    .clamp(0.5, 1.0);
                    facteur_modifie = true;
                } else if surcout_trich > 0.0 && creature.reputation_proche < -0.25 {
                    facteur_depense *=
                        1.0 + surcout_trich * (-creature.reputation_proche).clamp(0.0, 1.0);
                    facteur_modifie = true;
                }
            }
            if self.config.memoire_rapide.actif
                && self.config.memoire_rapide.ecologie_sociale_repetee
                && creature.bonus_cooperateur_social > 0.0
            {
                facteur_depense *= (1.0 - creature.bonus_cooperateur_social).clamp(0.5, 1.0);
                facteur_modifie = true;
            }
            let mut facteur_abri_froid = if self.config.niche.actif && creature.abri_nid > 0.0 {
                (1.0 - self.config.niche.reduction_froid_nid * creature.abri_nid).clamp(0.05, 1.0)
            } else {
                1.0
            };
            if self.config.objets_physiques.actif && creature.abri_objet_phys > 0.0 {
                let f_obj = (1.0
                    - self.config.objets_physiques.reduction_froid_liaison
                        * creature.abri_objet_phys)
                    .clamp(0.05, 1.0);
                facteur_abri_froid = facteur_abri_froid.min(f_obj);
            }
            let mut cout_corps = if cout_froid_nord > 0.0 {
                let nord = (creature.corps.position.y * inv_hauteur).clamp(0.0, 1.0);
                let r = creature.genome.rayon;
                creature.cout_corps + cout_froid_nord * nord * facteur_abri_froid / (r * r)
            } else {
                creature.cout_corps
            };
            if froid_nuit_effectif > 0.0 {
                let r = creature.genome.rayon;
                cout_corps += froid_nuit_effectif * facteur_abri_froid / (r * r);
            }
            if self.config.niche.actif && creature.energie_transportee > Energie::ZERO {
                let ratio_charge = (creature.energie_transportee.en_unites() as f32
                    / self.config.niche.energie_transport_max)
                    .clamp(0.0, 1.0);
                cout_corps += self.config.niche.cout_portage * ratio_charge;
            }
            let cout_yeux = if jour_actif && cout_vision_nocturne > 0.0 {
                creature.cout_yeux * (1.0 + cout_vision_nocturne * creature.genome.vision_nocturne)
            } else {
                creature.cout_yeux
            };
            let cout_delta = if self.config.flore.actif {
                self.config.flore.cout_plasticite_delta * creature.genome.plasticite_delta
            } else {
                0.0
            };
            let (cout_carapace, cout_cri) = if self.config.social.actif {
                let rapport = creature.genome.rayon / self.config.creatures.rayon;
                (
                    self.config.social.cout_carapace * creature.genome.carapace * rapport * rapport,
                    self.config.social.cout_cri * creature.cri,
                )
            } else {
                (0.0, 0.0)
            };
            let cout_vol = if self.config.vol.actif {
                let rapport = creature.genome.rayon / self.config.creatures.rayon;
                self.config.vol.cout_par_seconde(
                    creature.genome.vol,
                    creature.hauteur_vol,
                    creature.genome.carapace,
                    rapport * rapport,
                )
            } else {
                0.0
            };
            let cout_camouflage = if self.config.cognition.actif {
                let c_cam = self.config.cognition.cout_camouflage * creature.genome.camouflage;
                let c_hebb = if self.config.cognition.plasticite_hebb_active {
                    self.config.cognition.cout_plasticite_hebb * creature.genome.plasticite_hebb
                } else {
                    0.0
                };
                let c_meta = if self.config.cognition.meta_plasticite_active {
                    if let Pilote::Cerveau(cerveau) = &creature.pilote {
                        self.config.cognition.cout_synapse_plastique * cerveau.somme_eta_plastique()
                            + self.config.cognition.cout_neuromod_interne
                                * cerveau.nombre_modulateurs_internes() as f32
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                c_cam + c_hebb + c_meta
            } else {
                0.0
            };
            let (cout_venin, degats_poison) = if self.config.ecologie.actif {
                let cv = self.config.ecologie.cout_venin * creature.genome.venin;
                let dp = self.config.ecologie.degats_poison_par_s * creature.empoisonnement;
                if creature.empoisonnement > 0.0 {
                    creature.empoisonnement *= (-dt / self.config.ecologie.duree_poison).exp();
                    if creature.empoisonnement < 1e-4 {
                        creature.empoisonnement = 0.0;
                    }
                }
                (cv, dp)
            } else {
                (0.0, 0.0)
            };
            let cout_signal = if self.config.culture.actif {
                let base_sig =
                    self.config.culture.cout_signal * (creature.signal_a + creature.signal_b);
                let spec_sig = if self.config.culture.spectre_vocal_actif {
                    let e_acoust: f32 = creature.bandes_vocales.iter().map(|&b| b * b).sum();
                    self.config.culture.cout_spectre_vocal * e_acoust
                } else {
                    0.0
                };
                base_sig + spec_sig
            } else {
                0.0
            };
            let cout_memoire_sociale = if self.config.memoire_sociale.actif {
                self.config.memoire_sociale.cout_memoire_sociale * creature.genome.memoire_sociale
            } else {
                0.0
            };
            let cout_port_outil = if self.config.outils.actif && creature.objet_porte.is_some() {
                self.config.outils.cout_port_outil
            } else {
                0.0
            };
            let cout_memoire_rapide = if self.config.memoire_rapide.actif {
                self.config.memoire_rapide.cout_memoire_rapide
                    * creature.genome.capacite_memoire_rapide
            } else {
                0.0
            };
            let cout_port_obj_phys = if self.config.objets_physiques.actif
                && let Some(id_op) = creature.objet_physique_porte
            {
                let masse = self
                    .objets_physiques
                    .iter()
                    .find(|o| o.id == id_op)
                    .map_or(1.0, |o| o.masse);
                self.config.objets_physiques.cout_portage_par_masse * masse
            } else {
                0.0
            };
            let cout_total_par_s = cout_corps
                + cout_carapace
                + cout_vol
                + cout_camouflage
                + cout_venin
                + degats_poison
                + cout_deplaceur * poussee
                + cout_yeux
                + creature.cout_cerveau
                + cout_delta
                + cout_cri
                + cout_signal
                + cout_memoire_sociale
                + cout_port_outil
                + cout_memoire_rapide
                + cout_port_obj_phys
                // 0 sans prédation : `x + 0` vaut exactement `x`.
                + creature.cout_machoire;
            let cout = Energie::depuis_unites(if facteur_modifie {
                cout_total_par_s * facteur_depense * dt
            } else {
                cout_total_par_s * dt
            });
            let preleve = cout.min(creature.energie);
            creature.energie -= preleve;
            self.reservoir += preleve;
            // Bilan (mesure) : le détail par poste, ramené à ce qui a été
            // réellement prélevé si la réserve ne suffisait pas.
            let part = if cout > Energie::ZERO {
                preleve.en_unites() / cout.en_unites()
            } else {
                0.0
            };
            let poste =
                |valeur: f32| f64::from(valeur) * f64::from(facteur_depense) * f64::from(dt) * part;
            let b = &mut creature.bilan;
            b.depense_totale += preleve;
            b.depense_corps += poste(cout_corps + cout_carapace + cout_vol);
            b.depense_yeux += poste(cout_yeux);
            b.depense_cerveau += poste(creature.cout_cerveau + cout_cri);
            b.depense_machoire += poste(creature.cout_machoire);
            b.depense_deplaceurs += poste(cout_deplaceur * poussee);
            creature.age += 1;
            if creature.cooldown_migration > 0 {
                creature.cooldown_migration -= 1;
            }
            if self.config.vie_interieure.actif {
                let v = &self.config.vie_interieure;
                let nb_moteurs = creature.commandes.len().min(2);
                let effort = if nb_moteurs == 0 {
                    0.0
                } else {
                    creature.commandes[..nb_moteurs].iter().sum::<f32>() / nb_moteurs as f32
                };
                let s = v.seuil_effort_fatigue;
                let en_vol = self.config.vol.actif && creature.hauteur_vol > 0.5;
                if en_vol {
                    // Battre des ailes consomme de l'endurance en continu : l'oiseau doit
                    // périodiquement se poser pour se reposer (rendant les proies volantes
                    // accessibles au sol aux prédateurs terrestres).
                    let effort_vol = effort.max(0.75);
                    let taux_vol = ((effort_vol - s) / (1.0 - s)).max(0.45);
                    creature.fatigue =
                        (creature.fatigue + taux_vol * (dt / (v.duree_sprint * 1.35))).min(1.0);
                } else if effort > s {
                    creature.fatigue = (creature.fatigue
                        + ((effort - s) / (1.0 - s)) * (dt / v.duree_sprint))
                        .min(1.0);
                } else {
                    creature.fatigue =
                        (creature.fatigue - ((s - effort) / s) * (dt / v.duree_repos)).max(0.0);
                }
            }
            if creature.energie <= Energie::ZERO {
                creature.morte = true;
                self.morts_en_attente = true;
            }
        }
    }

    /// 10 bis. Croissance (étape 5c, choix C ; seulement si les petits
    ///     naissent plus petits que l'adulte). Chaque juvénile encore en vie
    ///     prend la taille de son âge (vieilli à l'étape 10) :
    ///     `rayon_adulte × (f + (1 − f) × min(a / T, 1))`. Arrivé à la taille
    ///     adulte, il cesse d'être juvénile. Aucune énergie ne bouge : le
    ///     corps a été payé en entier à la naissance.
    pub(super) fn croissance(&mut self, dt: f32) {
        let croissance = &self.config.croissance;
        for creature in &mut self.creatures {
            if !creature.en_croissance || creature.morte {
                continue;
            }
            // Âge en secondes, calculé en f64 pour rester exact sur de
            // longues vies, puis ramené en f32.
            let age = (creature.age as f64 * f64::from(dt)) as f32;
            let facteur = croissance.facteur(age);
            creature.prendre_taille(facteur);
            self.grille_corps_a_jour = false;
            if facteur >= 1.0 {
                creature.en_croissance = false;
            }
        }
    }

    /// 11. Morts et carcasses : l'énergie que porte encore la créature
    ///     (réserve + corps) devient des granules d'`energie_par_granule`,
    ///     posées dans un disque de rayon `3 × rayon` autour du corps ; le
    ///     reliquat (moins d'une granule, ou faute de place) retourne au
    ///     réservoir.
    pub(super) fn morts(&mut self) {
        if !self.morts_en_attente {
            return;
        }
        for i in 0..self.creatures.len() {
            if !self.creatures[i].morte {
                continue;
            }
            if self.bilans_morts.is_some() {
                let fin = if self.creatures[i].tuee_par.is_some() {
                    Fin::Tuee
                } else {
                    Fin::Faim
                };
                let releve = self.relever(i, fin);
                if let Some(bilans) = &mut self.bilans_morts {
                    bilans.push(releve);
                }
            }
            let creature = &mut self.creatures[i];
            let centre = creature.corps.position;
            let rayon_disque = RAYON_CARCASSE * creature.corps.rayon;
            let mut reste = creature.energie_totale();
            let age = creature.age;
            let tuee = creature.tuee_par.is_some();
            let juvenile = creature.en_croissance;
            let mort = Evenement::Mort {
                id: creature.id,
                age,
                granules_mangees: creature.granules_mangees,
                tuee_par: creature.tuee_par,
            };
            let entree = self.config.evolution.actif.then(|| EntreeArchive {
                id: creature.id,
                descendants: creature.descendants,
                generation: creature.generation,
                fondateur: creature.fondateur,
                genome: creature.genome.clone(),
            });
            creature.energie = Energie::ZERO;
            creature.energie_corps = Energie::ZERO;
            creature.energie_transportee = Energie::ZERO;
            let obj_lache = creature.objet_porte.take();
            if let Some(id_obj) = obj_lache
                && let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj)
            {
                obj.porteur = None;
                obj.position = centre;
            }
            let obj_phys_lache = creature.objet_physique_porte.take();
            if let Some(id_obj) = obj_phys_lache
                && let Some(obj) = self.objets_physiques.iter_mut().find(|o| o.id == id_obj)
            {
                obj.porteur = None;
                obj.position = centre;
            }
            self.noter(|| mort);
            if let Some(entree) = entree {
                self.archiver(entree);
            }

            while reste >= self.energie_par_granule {
                let Some(position) = self.place_dans_disque(centre, rayon_disque) else {
                    break;
                };
                reste -= self.energie_par_granule;
                self.creer_granule(position, OrigineGranule::Carcasse);
                self.cumuls.granules_de_carcasse += 1;
            }
            if let Some(sol) = &mut self.sol_vivant {
                sol.fertiliser(
                    centre,
                    self.config.largeur,
                    self.config.hauteur,
                    self.config.flore.engrais_carcasse,
                );
            }
            self.reservoir += reste;
            if tuee {
                self.cumuls.morts_tuees += 1;
                if juvenile {
                    self.cumuls.morts_tuees_juveniles += 1;
                }
            }
            self.cumuls.morts += 1;
            self.cumuls.somme_ages_morts += age;
        }
    }

    /// 12. Retraits groupés : une seule passe `retain` par `Vec`, qui garde
    ///     l'ordre des identifiants.
    pub(super) fn compacter(&mut self) {
        if self.retraits_en_attente {
            self.granules.retain(|g| !g.retiree);
            self.retraits_en_attente = false;
        }
        if self.morts_en_attente {
            self.creatures.retain(|c| !c.morte);
            self.morts_en_attente = false;
            self.grille_corps_a_jour = false;
            if self.config.reproduction.actif {
                self.registre_especes.synchroniser(&self.creatures);
            }
        }
    }

    /// Position tirée uniformément dans le monde, à `marge` des murs.
    pub(super) fn position_au_hasard(&mut self, marge: f32) -> Vec2 {
        Vec2::new(
            self.generateur
                .random_range(marge..self.config.largeur - marge),
            self.generateur
                .random_range(marge..self.config.hauteur - marge),
        )
    }

    /// Position d'un corps de rayon `rayon` tirée uniformément dans le
    /// monde, hors des obstacles. Sans obstacle, c'est exactement
    /// `position_au_hasard` (mêmes tirages, empreintes inchangées). Avec des
    /// obstacles, on tire à nouveau tant que le corps en touche un, au plus
    /// `TIRAGES_MAX_CORPS` fois ; la dernière position est alors gardée et
    /// la collision avec l'obstacle repousse le corps au pas suivant.
    pub(super) fn position_de_corps_au_hasard(&mut self, rayon: f32) -> Vec2 {
        self.position_de_corps_au_hasard_pour(rayon, 0.0)
    }

    /// Comme [`Self::position_de_corps_au_hasard`], en respectant le milieu
    /// praticable du gène `aquatique` (étape 8b.3c).
    pub(super) fn position_de_corps_au_hasard_pour(&mut self, rayon: f32, aquatique: f32) -> Vec2 {
        let mut position = self.position_au_hasard(rayon);
        for _ in 1..TIRAGES_MAX_CORPS {
            if !self.touche_un_obstacle_pour(position, rayon, aquatique) {
                break;
            }
            position = self.position_au_hasard(rayon);
        }
        position
    }

    /// Un disque de centre `position` et de rayon `rayon` touche-t-il un
    /// obstacle (mur de fourré ou zone impraticable du terrain 3D) ?
    pub(super) fn touche_un_obstacle_pour(
        &self,
        position: Vec2,
        rayon: f32,
        aquatique: f32,
    ) -> bool {
        if let Some(terrain) = &self.terrain
            && !terrain.est_praticable_pour(position, aquatique)
        {
            return true;
        }
        self.obstacles
            .iter()
            .any(|o| o.touche_disque(position, rayon))
    }

    /// Tire la position d'une granule qui naît du réservoir (départ ou
    /// repousse), à `marge` des murs. Sans gradient nord-sud, c'est
    /// exactement `position_au_hasard` (mêmes tirages, empreintes des étapes
    /// précédentes inchangées). Avec un gradient `g` (étape 5c), `x` reste
    /// uniforme et `y` suit une densité proportionnelle à `1 + g × (1 − 2t)`,
    /// où `t` va de 0 (sud, en bas) à 1 (nord, en haut) entre les marges.
    pub(super) fn position_de_granule_au_hasard(&mut self, marge: f32) -> Vec2 {
        let g = self.config.gradient_nord_sud;
        if g == 0.0 {
            return self.position_au_hasard(marge);
        }
        let periode = self.config.periode_saison_nourriture;
        if periode > 0.0 {
            // Saisons rapides (étape 7b) : la zone fertile tourne autour de
            // l'îlot avec une période `periode` (en secondes simulées).
            let phi =
                (TAU as f64 * (self.temps_simule() / f64::from(periode)).rem_euclid(1.0)) as f32;
            let (sin_p, cos_p) = phi.sin_cos();
            let ux: f32 = self.generateur.random();
            let uy: f32 = self.generateur.random();
            let tx = inverser_gradient_signe(g * cos_p, ux);
            let ty = inverser_gradient_signe(g * sin_p, uy);
            return Vec2::new(
                marge + tx * (self.config.largeur - 2.0 * marge),
                marge + ty * (self.config.hauteur - 2.0 * marge),
            );
        }
        let x = self
            .generateur
            .random_range(marge..self.config.largeur - marge);
        // Un seul tirage uniforme `u`, puis inversion de la fonction de
        // répartition F(t) = t + g × (t − t²). La racine de g t² − (1 + g) t
        // + u = 0 qui tombe dans [0 ; 1] s'écrit, sans diviser par g :
        // t = 2u / ((1 + g) + √((1 + g)² − 4 g u)).
        let u: f32 = self.generateur.random();
        let un_plus_g = 1.0 + g;
        let discriminant = (un_plus_g * un_plus_g - 4.0 * g * u).max(0.0);
        let t = (2.0 * u / (un_plus_g + discriminant.sqrt())).clamp(0.0, 1.0);
        let y = marge + t * (self.config.hauteur - 2.0 * marge);
        Vec2::new(x, y)
    }

    /// Le réservoir contient-il assez d'énergie pour une granule ?
    pub(super) fn reservoir_permet_une_granule(&self) -> bool {
        self.reservoir >= self.energie_par_granule
    }

    /// Rang de la granule `id` dans le `Vec` (encore présente, non marquée).
    pub(super) fn rang_granule(&self, id: Identifiant) -> Option<usize> {
        let rang = self.granules.binary_search_by_key(&id, |g| g.id).ok()?;
        (!self.granules[rang].retiree).then_some(rang)
    }

    /// Marque la granule de rang `rang` pour retrait : elle sort tout de
    /// suite de la grille (personne ne peut plus la voir ni la manger) et
    /// du décompte des granules. Renvoie son énergie, que l'appelant doit
    /// transférer (au réservoir ou à une créature). Le `Vec` sera compacté
    /// en fin de pas.
    pub(super) fn marquer_granule_retiree(&mut self, rang: usize) -> Energie {
        let granule = &mut self.granules[rang];
        debug_assert!(!granule.retiree, "granule retirée deux fois");
        granule.retiree = true;
        let (id, energie) = (granule.id, granule.energie);
        self.grille_granules.retirer(id, granule.position);
        self.granules_vue_sale = true;
        self.energie_granules -= energie;
        self.retraits_en_attente = true;
        self.noter(|| Evenement::RetraitGranule { id });
        energie
    }

    /// Tire une position libre (à `rayon_granule` des murs, sans chevaucher
    /// une autre granule) et y crée une granule, dont l'énergie est prise
    /// dans le réservoir. Jusqu'à 1 + 10 tirages ; renvoie `false` si aucun
    /// n'a abouti. L'appelant vérifie d'abord que le réservoir suffit.
    pub(super) fn placer_granule(&mut self, origine: OrigineGranule) -> bool {
        // Niveau 2 : germination locale par graine autour d'une plante vivante
        // (uniquement les plantes non toxiques ou avec probabilité réduite si
        // toxique, pour empêcher les baies toxiques non mangées de monopoliser
        // le budget d'énergie).
        if self.config.flore.actif
            && self.config.flore.flore_evolutive
            && origine == OrigineGranule::Repousse
            && !self.granules.is_empty()
            && self.generateur.random::<f32>() < self.config.flore.part_graines_locales
        {
            let n_g = self.granules.len();
            let idx = self.generateur.random_range(0..n_g);
            let mere = &self.granules[idx];
            let mere_toxique = self.espece_est_toxique(mere.espece);
            if !mere.retiree
                && mere.origine != OrigineGranule::Carcasse
                && (!mere_toxique || self.generateur.random::<f32>() < 0.15)
            {
                let (centre_mere, espece_mere) = (mere.position, mere.espece);
                if let Some(pos) = self.place_dans_disque(centre_mere, RAYON_GRAINE_LOCALE) {
                    let terrain_ok = self.terrain.as_ref().is_none_or(|t| {
                        t.granule_autorisee(pos)
                            && (t.fertilite(pos) >= 1.0
                                || self.generateur.random::<f32>() <= t.fertilite(pos))
                    });
                    let sol_ok = self.sol_vivant.as_ref().is_none_or(|sol| {
                        let f = sol.fertilite_en(pos, self.config.largeur, self.config.hauteur);
                        f >= 1.0 || self.generateur.random::<f32>() <= f
                    });
                    if terrain_ok && sol_ok {
                        let facteur = self.facteur_energie_espece(espece_mere);
                        let e_cible =
                            Energie::depuis_unites(self.config.energie_par_granule * facteur);
                        let (esp, energie) = if self.reservoir >= e_cible {
                            (espece_mere, e_cible)
                        } else {
                            (0, self.energie_par_granule)
                        };
                        self.reservoir -= energie;
                        self.creer_granule_complete(pos, origine, esp, energie);
                        if esp > 0
                            && self.generateur.random::<f32>()
                                < self.config.flore.proba_mutation_flore
                            && let Some(fd) = &mut self.flore_dynamique
                        {
                            fd.muter_espece(esp, &mut self.generateur);
                        }
                        return true;
                    }
                }
            }
        }

        let r = self.config.rayon_granule;
        for _ in 0..=NOUVEAUX_TIRAGES_GRANULE {
            let position = self.position_de_granule_au_hasard(r);
            if let Some(terrain) = &self.terrain {
                if !terrain.granule_autorisee(position) {
                    continue;
                }
                let fert = terrain.fertilite(position);
                if fert < 1.0 && self.generateur.random::<f32>() > fert {
                    continue;
                }
            }
            if let Some(sol) = &self.sol_vivant {
                let fert_sol = sol.fertilite_en(position, self.config.largeur, self.config.hauteur);
                if fert_sol < 1.0 && self.generateur.random::<f32>() > fert_sol {
                    continue;
                }
            }
            if self.position_libre_pour_granule(position) {
                if self.config.flore.actif {
                    let u: f32 = self.generateur.random();
                    let (espece, energie) = if let Some(fd) = &self.flore_dynamique {
                        let part_speciales = (self.config.flore.part_fruits
                            + self.config.flore.part_toxiques)
                            .clamp(0.0, 1.0);
                        if u < part_speciales {
                            let esp = fd.tirer_espece_speciale(&mut self.generateur);
                            let e_cible = Energie::depuis_unites(
                                self.config.energie_par_granule * fd.facteur_energie(esp),
                            );
                            if self.reservoir >= e_cible {
                                (esp, e_cible)
                            } else {
                                (0, self.energie_par_granule)
                            }
                        } else {
                            (0, self.energie_par_granule)
                        }
                    } else {
                        let flore = &self.config.flore;
                        if u < flore.part_fruits {
                            let e_fruit = Energie::depuis_unites(
                                self.config.energie_par_granule * flore.facteur_energie_fruit,
                            );
                            if self.reservoir >= e_fruit {
                                (flore.espece_fruit, e_fruit)
                            } else {
                                (0, self.energie_par_granule)
                            }
                        } else if u < flore.part_fruits + flore.part_toxiques {
                            (flore.espece_toxique, self.energie_par_granule)
                        } else {
                            (0, self.energie_par_granule)
                        }
                    };
                    self.reservoir -= energie;
                    self.creer_granule_complete(position, origine, espece, energie);
                } else {
                    self.reservoir -= self.energie_par_granule;
                    self.creer_granule(position, origine);
                }
                return true;
            }
        }
        false
    }

    /// Tire une position libre pour une granule de carcasse, uniformément
    /// dans un disque, avec les mêmes règles qu'à la repousse (à
    /// `rayon_granule` des murs, sans chevauchement ; 1 + 10 tirages).
    pub(super) fn place_dans_disque(&mut self, centre: Vec2, rayon_disque: f32) -> Option<Vec2> {
        let r = self.config.rayon_granule;
        let (largeur, hauteur) = (self.config.largeur, self.config.hauteur);
        for _ in 0..=NOUVEAUX_TIRAGES_GRANULE {
            // La racine carrée rend le tirage uniforme sur la surface du disque.
            let distance = rayon_disque * self.generateur.random::<f32>().sqrt();
            let angle = self.generateur.random::<f32>() * TAU;
            let position = centre + Vec2::depuis_angle(angle) * distance;
            let dans_le_monde = position.x >= r
                && position.x <= largeur - r
                && position.y >= r
                && position.y <= hauteur - r;
            if dans_le_monde && self.position_libre_pour_granule(position) {
                return Some(position);
            }
        }
        None
    }

    /// Aucune granule présente ne chevauche une granule placée en
    /// `position`, et celle-ci ne touche aucun obstacle.
    pub(super) fn position_libre_pour_granule(&mut self, position: Vec2) -> bool {
        if self.touche_un_obstacle_pour(position, self.config.rayon_granule, 0.5) {
            return false;
        }
        self.grille_granules.voisins_dans(
            position,
            self.config.rayon_granule,
            &mut self.tampon_voisins,
        );
        self.tampon_voisins.is_empty()
    }

    /// Crée une granule d'`energie_par_granule` en `position`. L'énergie doit
    /// déjà avoir été retirée de son compartiment d'origine par l'appelant.
    pub(super) fn creer_granule(&mut self, position: Vec2, origine: OrigineGranule) {
        self.creer_granule_complete(position, origine, 0, self.energie_par_granule);
    }

    pub(super) fn creer_granule_complete(
        &mut self,
        position: Vec2,
        origine: OrigineGranule,
        espece: u8,
        energie: Energie,
    ) {
        let id = self.nouvel_identifiant();
        self.granules.push(Granule {
            id,
            position,
            energie,
            origine,
            espece,
            age: 0,
            retiree: false,
        });
        self.grille_granules
            .inserer(id, position, self.config.rayon_granule);
        self.granules_vue_sale = true;
        self.energie_granules += energie;
        self.noter(|| Evenement::ApparitionGranule {
            id,
            position,
            energie,
            origine,
        });
    }

    /// 11 bis. Pourrissement des carcasses (étape 5c) : les granules de
    ///     carcasse vieillissent à chaque pas et disparaissent quand elles
    ///     atteignent `predation.duree_carcasse`, en rendant leur énergie au
    ///     réservoir (cycle fermé).
    pub(super) fn pourrir_carcasses(&mut self, dt: f32) {
        let duree = self.config.predation.duree_carcasse;
        let pourrir_fruits = self.config.ecologie.actif
            && self.config.ecologie.niche_omnivore
            && self.config.flore.actif;
        let conservation_nid_pas = if self.config.niche.actif
            && !self.nids.is_empty()
            && self.config.niche.facteur_conservation_nid > 0.0
        {
            (1.0 / self.config.niche.facteur_conservation_nid)
                .round()
                .max(1.0) as u64
        } else {
            1
        };
        for rang in 0..self.granules.len() {
            if self.granules[rang].retiree {
                continue;
            }
            let est_carcasse = self.granules[rang].origine == OrigineGranule::Carcasse;
            let est_fruit_perissable = pourrir_fruits
                && !est_carcasse
                && self.config.flore.est_fruit(self.granules[rang].espece);
            if !est_carcasse && !est_fruit_perissable {
                continue;
            }
            if conservation_nid_pas > 1 && !self.nombre_de_pas.is_multiple_of(conservation_nid_pas)
            {
                let pos_g = self.granules[rang].position;
                let dans_nid = self.nids.iter().any(|n| {
                    n.energie_structure > Energie::ZERO && (n.position - pos_g).norme() < n.rayon
                });
                if dans_nid {
                    continue;
                }
            }
            self.granules[rang].age += 1;
            if self.granules[rang].age as f32 * dt >= duree {
                let energie = self.marquer_granule_retiree(rang);
                self.reservoir += energie;
            }
        }
    }

    /// Crée une bille d'essai immobile, à une position tirée au hasard.
    pub(super) fn ajouter_bille(&mut self) {
        let id = self.nouvel_identifiant();
        let position = self.position_de_corps_au_hasard(RAYON_BILLE);
        self.billes.push(BilleEssai {
            id,
            corps: CorpsPhysique::new(position, MASSE_BILLE, RAYON_BILLE),
            generateur: rng::deriver(self.config.graine, id),
        });
        self.grille_corps_a_jour = false;
    }
}
