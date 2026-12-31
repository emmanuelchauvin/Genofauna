//! Niche écologique, culture/signaux vocaux, mémoire sociale et contrôles causaux.

use super::*;

impl Monde {
    /// 9 bis. Morsures (prédation active). Les mordeurs, par identifiant
    ///     croissant, chacun muni d'une mâchoire et encore en vie. La
    ///     mâchoire est à l'avant du corps (comme la bouche). Une créature
    ///     est mordue si son centre est à moins de
    ///     `rayon_cible + portee_machoire` de la mâchoire et si
    ///     `rayon_cible ≤ rayon_mordeur × rapport_taille_max` et, avec
    ///     `epargner_sa_lignee`, si elle n'est pas de la lignée du mordeur
    ///     (`ConfigPredation::peut_mordre`) ; toutes celles
    ///     qui le sont, par identifiant croissant. Une morsure prend à la
    ///     victime `force_morsure × taille × dt` de sa réserve (au plus ce
    ///     qu'elle a) ; le mordeur en assimile la part
    ///     `regime × rendement_predation`, sans dépasser `energie_max` ; le
    ///     reste va au réservoir. Une victime dont la réserve tombe à zéro
    ///     meurt **tuée** : la même part de son corps va au mordeur (sans
    ///     dépasser `energie_max`), la part non assimilable au réservoir, et
    ///     ce que le mordeur ne peut plus absorber reste dans le corps, qui
    ///     devient une carcasse à l'étape 11.
    /// 9 bis-niche. Construction de niche physique (étape 12) :
    ///     - dépôt des granules transportées en poche (conservation exacte),
    ///     - construction / entretien des nids (transfert exact créature → nid),
    ///     - érosion naturelle des nids (retour exact nid → réservoir).
    pub(super) fn appliquer_niche(&mut self, dt: f32) {
        let cfg = self.config.niche.clone();
        let delai_pas = (cfg.delai_transport / self.config.pas_de_temps)
            .round()
            .max(1.0) as u16;
        let reserve_securite = Energie::depuis_unites(30.0);
        let energie_nid_max = Energie::depuis_unites(cfg.energie_nid_max);
        let delta_construction = Energie::depuis_unites(cfg.debit_construction_nid * dt);
        let dist_min_nids = cfg.rayon_nid * 2.2;
        let hebb_actif = self.config.cognition.neuromodulation_synaptique_active()
            || self.config.memoire_rapide.actif;
        let vol_actif = self.config.vol.actif;

        // Dépôts à créer après la boucle sur les créatures.
        let mut depots: Vec<(Vec2, u8, Energie)> = Vec::new();
        // Soins parentaux au nid à appliquer après la boucle (passage 12b).
        let mut soins_nid: Vec<(usize, Vec2, f32, u32, Identifiant, u8, Energie)> = Vec::new();
        // Nouveaux nids à créer après la boucle sur les créatures.
        let mut nouveaux_nids: Vec<(Vec2, Energie, u32, Identifiant)> = Vec::new();

        for i in 0..self.creatures.len() {
            let creature = &mut self.creatures[i];
            if creature.morte {
                continue;
            }
            if creature.cooldown_niche > 0 {
                creature.cooldown_niche -= 1;
            }
            if vol_actif && creature.hauteur_vol > crate::vol::HAUTEUR_CONTACT_VOL {
                continue;
            }
            let act = creature.action_niche;

            // 1. Dépôt d'une granule transportée (zone moyenne).
            if (SEUIL_TRANSPORT..SEUIL_CONSTRUIRE_NID).contains(&act)
                && creature.cooldown_niche == 0
                && creature.energie_transportee > Energie::ZERO
            {
                let e = creature.energie_transportee;
                let esp = creature.espece_transportee;
                let pos = creature.corps.position;
                creature.energie_transportee = Energie::ZERO;
                creature.cooldown_niche = delai_pas;
                // Si déposée dans un nid allié, on crédite le nid (et on tente le soin parental
                // direct aux juvéniles du nid, passage 12b).
                let mut nid_allie_trouve: Option<(Vec2, f32)> = None;
                for nid in &mut self.nids {
                    if nid.est_allie(creature.espece_id, creature.fondateur)
                        && (nid.position - pos).norme() < nid.rayon
                    {
                        nid.depots_caches = nid.depots_caches.saturating_add(1);
                        nid_allie_trouve = Some((nid.position, nid.rayon));
                        if hebb_actif {
                            creature.neuromodulateur = (creature.neuromodulateur + 0.25).min(1.0);
                        }
                        break;
                    }
                }
                if let Some((nid_pos, nid_r)) = nid_allie_trouve
                    && cfg.soin_juveniles_nid
                {
                    soins_nid.push((
                        i,
                        nid_pos,
                        nid_r,
                        creature.espece_id,
                        creature.fondateur,
                        esp,
                        e,
                    ));
                } else {
                    depots.push((pos, esp, e));
                }
                continue;
            }

            // 2. Construction / entretien d'un nid (zone haute).
            if act >= SEUIL_CONSTRUIRE_NID
                && delta_construction > Energie::ZERO
                && creature.energie > reserve_securite
            {
                let dispo = creature.energie - reserve_securite;
                let invest = delta_construction.min(dispo);
                if invest <= Energie::ZERO {
                    continue;
                }
                let pos = creature.corps.position;
                // Cherche un nid allié existant à portée d'entretien.
                let mut nid_allie_proche: Option<usize> = None;
                let mut trop_proche_autre = false;
                for (idx, nid) in self.nids.iter().enumerate() {
                    let d = (nid.position - pos).norme();
                    if d < dist_min_nids {
                        if nid.est_allie(creature.espece_id, creature.fondateur) {
                            nid_allie_proche = Some(idx);
                            break;
                        } else {
                            trop_proche_autre = true;
                        }
                    }
                }
                if let Some(idx) = nid_allie_proche {
                    let nid = &mut self.nids[idx];
                    if nid.energie_structure < energie_nid_max {
                        let ajout = invest.min(energie_nid_max - nid.energie_structure);
                        creature.energie -= ajout;
                        creature.bilan.depense_totale += ajout;
                        nid.energie_structure += ajout;
                    }
                } else if !trop_proche_autre
                    && self.nids.len() + nouveaux_nids.len() < cfg.max_nids
                    && !nouveaux_nids
                        .iter()
                        .any(|(p, _, _, _)| (*p - pos).norme() < dist_min_nids)
                {
                    let ajout = invest.min(energie_nid_max);
                    creature.energie -= ajout;
                    creature.bilan.depense_totale += ajout;
                    nouveaux_nids.push((pos, ajout, creature.espece_id, creature.fondateur));
                }
            }
        }

        // Étape 12b : soin parental direct aux juvéniles alliés affamés dans le nid (conservation exacte).
        for (idx_parent, nid_pos, nid_r, esp_p, fond_p, esp_g, mut reste_e) in soins_nid {
            let mut meilleur_juv: Option<usize> = None;
            let mut min_energie = self.energie_max_creature;
            for (j, cand) in self.creatures.iter().enumerate() {
                if j == idx_parent || cand.morte || !cand.en_croissance {
                    continue;
                }
                if cand.energie >= min_energie {
                    continue;
                }
                let allie = if esp_p > 0 && cand.espece_id > 0 {
                    esp_p == cand.espece_id
                } else {
                    fond_p == cand.fondateur
                };
                if allie && (cand.corps.position - nid_pos).norme() < nid_r {
                    min_energie = cand.energie;
                    meilleur_juv = Some(j);
                }
            }
            if let Some(j) = meilleur_juv {
                let place = self.energie_max_creature - self.creatures[j].energie;
                let donne = reste_e.min(place);
                if donne > Energie::ZERO {
                    self.creatures[j].energie += donne;
                    self.creatures[j].bilan.gagne_plantes += donne;
                    reste_e -= donne;
                    if hebb_actif {
                        self.creatures[idx_parent].neuromodulateur =
                            (self.creatures[idx_parent].neuromodulateur + 0.35).min(1.0);
                        self.creatures[j].neuromodulateur =
                            (self.creatures[j].neuromodulateur + 0.30).min(1.0);
                    }
                }
            }
            if reste_e > Energie::ZERO {
                let pos_parent = self.creatures[idx_parent].corps.position;
                depots.push((pos_parent, esp_g, reste_e));
            }
        }

        // Création des granules déposées (énergie déjà prélevée de `energie_transportee`).
        for (pos, esp, e) in depots {
            let marge = self.config.rayon_granule;
            let pos_valide = Vec2::new(
                pos.x.clamp(marge, self.config.largeur - marge),
                pos.y.clamp(marge, self.config.hauteur - marge),
            );
            self.creer_granule_complete(pos_valide, OrigineGranule::Repousse, esp, e);
        }

        // Création des nouveaux nids.
        for (pos, energie_structure, espece_id, fondateur) in nouveaux_nids {
            let id = self.nouvel_identifiant();
            self.nids.push(Nid {
                id,
                position: pos,
                rayon: cfg.rayon_nid,
                energie_structure,
                espece_id,
                fondateur,
                age: 0,
                depots_caches: 0,
            });
        }

        // 3. Érosion naturelle des nids (retour exact au réservoir).
        let erosion = Energie::depuis_unites(cfg.taux_erosion_nid * dt);
        for nid in &mut self.nids {
            let perte = erosion.min(nid.energie_structure);
            nid.energie_structure -= perte;
            self.reservoir += perte;
            nid.age += 1;
        }
        self.nids.retain(|n| n.energie_structure > Energie::ZERO);
    }

    /// 9 ter. Transmission culturelle, imitation mentor → apprenant et mesure
    ///        passive d'information mutuelle du proto-langage (étape 13).
    ///
    /// Cadencée tous les 15 pas (~0,5 s simulé) pour conjuguer coût CPU
    /// négligeable, apprentissage lisse et déterminisme strict.
    pub(super) fn appliquer_culture(&mut self, dt: f32) {
        const PERIODE_CULTURE: u64 = 15;
        if !self.nombre_de_pas.is_multiple_of(PERIODE_CULTURE) {
            return;
        }
        let cfg = self.config.culture.clone();
        let flore_actif = self.config.flore.actif;
        let niche_actif = self.config.niche.actif;
        let dt_eff = dt * PERIODE_CULTURE as f32;

        // 1. Imitation comportementale et transfert de mémoire gustative DeltaNet.
        if cfg.rayon_imitation > 0.0
            && (cfg.taux_imitation > 0.0 || (flore_actif && cfg.taux_transmission_delta > 0.0))
        {
            if !self.grille_corps_a_jour {
                self.reconstruire_grille_corps();
            }
            let r2 = cfg.rayon_imitation * cfg.rayon_imitation;
            let n = self.creatures.len();
            let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);
            let mut transferts: Vec<(usize, [f32; 8], usize, f32, crate::flore::MemoireDelta)> =
                Vec::new();

            for i in 0..n {
                let app = &self.creatures[i];
                if app.morte || (!app.en_croissance && app.genome.plasticite_hebb < 0.15) {
                    continue;
                }
                let pos_i = app.corps.position;
                let esp_i = app.espece_id;
                let classe_i = app.genome.classe();
                let age_i = app.age;
                let energie_i = app.energie;

                self.grille_corps
                    .voisins_rangs_dans(pos_i, cfg.rayon_imitation, &mut voisins);
                let mut meilleur: Option<(usize, u32, i64, Identifiant)> = None;
                for &(id_autre, rang_autre) in &voisins {
                    if rang_autre == u32::MAX {
                        continue;
                    }
                    let j = rang_autre as usize;
                    if j == i || j >= n {
                        continue;
                    }
                    let cand = &self.creatures[j];
                    if cand.morte || cand.age <= age_i || cand.energie <= energie_i {
                        continue;
                    }
                    let allie = if esp_i > 0 && cand.espece_id > 0 {
                        esp_i == cand.espece_id
                    } else {
                        classe_i == cand.genome.classe()
                    };
                    if !allie || (cand.corps.position - pos_i).norme_carre() > r2 {
                        continue;
                    }
                    let cle = (cand.descendants, cand.energie.milliemes());
                    match meilleur {
                        None => meilleur = Some((j, cle.0, cle.1, id_autre)),
                        Some((_, d_best, e_best, id_best))
                            if cle > (d_best, e_best)
                                || (cle == (d_best, e_best) && id_autre < id_best) =>
                        {
                            meilleur = Some((j, cle.0, cle.1, id_autre));
                        }
                        _ => {}
                    }
                }
                if let Some((j, _, _, _)) = meilleur {
                    let mentor = &self.creatures[j];
                    let mut cmds = [0.0f32; 8];
                    let nb_cmd = mentor.commandes.len().min(8);
                    cmds[..nb_cmd].copy_from_slice(&mentor.commandes[..nb_cmd]);
                    transferts.push((
                        i,
                        cmds,
                        nb_cmd,
                        mentor.corps.orientation,
                        mentor.memoire_delta,
                    ));
                }
            }
            self.tampon_voisins_rangs = voisins;

            for (i, cmds_mentor, nb_cmd, ori_mentor, delta_mentor) in transferts {
                let app = &mut self.creatures[i];
                let mult_juv = if app.en_croissance {
                    cfg.bonus_imitation_juvenile
                } else {
                    1.0
                };
                let mut modifie = false;
                let alignes = (ori_mentor - app.corps.orientation).cos() > 0.7;
                let taux_cerv = cfg.taux_imitation
                    * dt_eff
                    * (0.08 + 0.92 * app.genome.plasticite_hebb)
                    * mult_juv;
                if taux_cerv > 0.0
                    && let Pilote::Cerveau(cerveau) = &mut app.pilote
                    && cerveau.appliquer_imitation_culturelle(
                        &app.entrees,
                        &app.etats_caches,
                        &app.commandes,
                        &cmds_mentor[..nb_cmd],
                        taux_cerv,
                        alignes,
                    )
                {
                    modifie = true;
                }
                if flore_actif && cfg.taux_transmission_delta > 0.0 {
                    let taux_delta = (cfg.taux_transmission_delta * dt_eff * mult_juv).min(1.0);
                    if app
                        .memoire_delta
                        .copier_culturellement(&delta_mentor, taux_delta)
                    {
                        modifie = true;
                    }
                }
                if modifie {
                    self.stats_proto_langage.imitations_cumulees += 1;
                }
            }
        }

        // 2. Mesure passive de l'information mutuelle de Shannon (lecture seule,
        //    aucune récompense scriptée : l'évolution choisit librement le code).
        for c in &self.creatures {
            if c.morte {
                continue;
            }
            let sig = code_signal(c.signal_a, c.signal_b);
            let mot_g = c.commandes.first().copied().unwrap_or(0.0);
            let mot_d = c.commandes.get(1).copied().unwrap_or(0.0);
            let ctx = if c.peur >= 0.35 {
                1 // danger
            } else if niche_actif
                && (c.energie_transportee > Energie::ZERO
                    || c.action_niche >= SEUIL_TRANSPORT
                    || c.abri_nid >= 0.5)
            {
                3 // niche / transport / abri
            } else if c.genome.machoire.is_some() && (mot_g + mot_d) >= 1.35 && c.faim >= 0.30 {
                4 // chasse active
            } else if c.faim >= 0.55 {
                2 // faim
            } else {
                0 // calme
            };
            self.stats_proto_langage.noter_emission(sig, ctx);

            let recu = code_signal(c.ecoute_a, c.ecoute_b);
            let action = if niche_actif && c.action_niche >= SEUIL_TRANSPORT {
                3 // action niche
            } else if (mot_g + mot_d) >= 1.45 {
                1 // sprint / fuite / poursuite
            } else if (mot_g - mot_d).abs() >= 0.35 {
                2 // virage / réorientation
            } else {
                0 // calme / croisière
            };
            self.stats_proto_langage.noter_reception(recu, action);
        }
    }

    /// Étape 17b-bis : si une créature prélève de la nourriture dans un nid actif
    /// sans entretenir ce nid, les témoins alliés à ce nid mémorisent cet individu
    /// comme tricheur/pilleur (dilemme social naturel entre congénères sosies).
    pub(super) fn noter_pillage_nid_si_applicable(
        &mut self,
        rang_voleur: usize,
        pos_granule: Vec2,
    ) {
        if !self.config.memoire_sociale.actif
            || !self.config.memoire_sociale.kleptoparasitisme_actif
            || !self.config.niche.actif
            || self.nids.is_empty()
        {
            return;
        }
        if self.creatures[rang_voleur].action_niche >= SEUIL_CONSTRUIRE_NID {
            return;
        }
        let e_max_n = self.config.niche.energie_nid_max;
        let Some((nid_esp, nid_fond)) = self.nids.iter().find_map(|nid| {
            (nid.integrite(e_max_n) >= 0.25 && (nid.position - pos_granule).norme() < nid.rayon)
                .then_some((nid.espece_id, nid.fondateur))
        }) else {
            return;
        };
        let id_voleur = self.creatures[rang_voleur].id;
        let classe_v = self.creatures[rang_voleur].genome.classe();
        self.propager_trahison_temoins(
            pos_granule,
            id_voleur,
            0,
            nid_esp,
            nid_fond,
            classe_v,
            0.60,
        );
    }

    /// Étape 17b-bis : propage une pénalité de réputation aux témoins alliés
    /// présents dans `portee_reconnaissance` d'une agression ou d'un pillage.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn propager_trahison_temoins(
        &mut self,
        pos: Vec2,
        id_auteur: Identifiant,
        id_victime: Identifiant,
        espece_cible: u32,
        fondateur_cible: Identifiant,
        classe_cible: Classe,
        facteur_penalite: f32,
    ) {
        let portee = self.config.memoire_sociale.portee_reconnaissance;
        let pen_base = self.config.memoire_sociale.penalite_trahison * facteur_penalite;
        let capacite = self.config.memoire_sociale.capacite;
        if portee <= 0.0 || pen_base <= 0.0 {
            return;
        }
        let r2 = portee * portee;
        let min_b = Vec2::new(pos.x - portee, pos.y - portee);
        let max_b = Vec2::new(pos.x + portee, pos.y + portee);
        let creatures = &mut self.creatures;
        self.grille_corps.parcourir_boite(min_b, max_b, |entree| {
            let r_idx = entree.rang;
            if r_idx == u32::MAX {
                return;
            }
            let k = r_idx as usize;
            if k >= creatures.len() {
                return;
            }
            let temoin = &mut creatures[k];
            if temoin.morte
                || temoin.id == id_auteur
                || temoin.id == id_victime
                || temoin.genome.memoire_sociale <= 0.01
            {
                return;
            }
            let allie = if espece_cible > 0 && temoin.espece_id > 0 {
                espece_cible == temoin.espece_id
            } else if fondateur_cible > 0 {
                fondateur_cible == temoin.fondateur
            } else {
                classe_cible == temoin.genome.classe()
            };
            if !allie {
                return;
            }
            let d = temoin.corps.position - pos;
            if d.x * d.x + d.y * d.y <= r2 {
                let fm = temoin.genome.memoire_sociale;
                temoin.memoire_sociale.enregistrer_interaction(
                    id_auteur,
                    -pen_base * fm,
                    0.45 * fm,
                    capacite,
                );
            }
        });
    }

    /// 9 quater. Mémoire sociale individuelle (étape 17b — Palier 2) :
    /// déclin exponentiel lent de la mémoire associative, renforcement
    /// positif lors d'une coexistence pacifique bénéfique avec un voisin allié,
    /// et éventuel kleptoparasitisme de poche au contact (étape 17b-bis,
    /// conservation exacte `Energie(i64)`).
    ///
    /// Cadencée tous les 15 pas (~0,5 s simulé) : coût CPU négligeable et
    /// déterminisme strict.
    pub(super) fn appliquer_memoire_sociale(&mut self, dt: f32) {
        const PERIODE_MEMOIRE_SOCIALE: u64 = 15;
        if !self.nombre_de_pas.is_multiple_of(PERIODE_MEMOIRE_SOCIALE) {
            return;
        }
        let cfg = self.config.memoire_sociale.clone();
        let dt_eff = dt * PERIODE_MEMOIRE_SOCIALE as f32;
        let facteur_declin = (-cfg.declin_par_s * dt_eff).exp();

        if cfg.actif {
            for c in &mut self.creatures {
                if !c.morte {
                    c.memoire_sociale.decliner(facteur_declin);
                }
            }
        }

        if !self.grille_corps_a_jour {
            self.reconstruire_grille_corps();
        }
        let n = self.creatures.len();
        let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);

        // 1. Coexistence pacifique bénéfique → réputation positive (mode 17b uniquement).
        if cfg.actif && cfg.portee_reconnaissance > 0.0 && cfg.gain_interaction_positive > 0.0 {
            let r2 = cfg.portee_reconnaissance * cfg.portee_reconnaissance;
            let mut ajouts: Vec<(usize, Identifiant, f32, f32)> = Vec::new();

            for i in 0..n {
                let c = &self.creatures[i];
                if c.morte || c.genome.memoire_sociale <= 0.01 {
                    continue;
                }
                let contexte_positif = c.neuromodulateur > 0.05
                    || c.abri_nid > 0.25
                    || c.ecoute_a.max(c.ecoute_b) > 0.25;
                if !contexte_positif {
                    continue;
                }
                let pos_i = c.corps.position;
                let esp_i = c.espece_id;
                let classe_i = c.genome.classe();
                let force_mem = c.genome.memoire_sociale;
                self.grille_corps.voisins_rangs_dans(
                    pos_i,
                    cfg.portee_reconnaissance,
                    &mut voisins,
                );
                for &(id_autre, rang_autre) in &voisins {
                    if rang_autre == u32::MAX {
                        continue;
                    }
                    let j = rang_autre as usize;
                    if j == i || j >= n {
                        continue;
                    }
                    let autre = &self.creatures[j];
                    if autre.morte {
                        continue;
                    }
                    let allie = if esp_i > 0 && autre.espece_id > 0 {
                        esp_i == autre.espece_id
                    } else {
                        classe_i == autre.genome.classe()
                    };
                    if !allie || (autre.corps.position - pos_i).norme_carre() > r2 {
                        continue;
                    }
                    // En mode kleptoparasitisme, un tricheur avéré ne regagne pas de crédit
                    // simplement en restant à proximité.
                    if cfg.kleptoparasitisme_actif
                        && c.memoire_sociale.consulter(id_autre).0 < -0.15
                    {
                        continue;
                    }
                    ajouts.push((
                        i,
                        id_autre,
                        cfg.gain_interaction_positive * dt_eff * force_mem,
                        0.20 * dt_eff * force_mem,
                    ));
                }
            }

            for (i, id_autre, d_rep, d_fam) in ajouts {
                self.creatures[i].memoire_sociale.enregistrer_interaction(
                    id_autre,
                    d_rep,
                    d_fam,
                    cfg.capacite,
                );
            }
        }

        // 2. Étape 17b-bis : kleptoparasitisme de poche au contact (transfert exact Energie(i64)).
        let mut vols_temoins: Vec<(Vec2, Identifiant, Identifiant, u32, Identifiant, Classe)> =
            Vec::new();
        if cfg.kleptoparasitisme_actif && cfg.part_vol_poche > 0.0 && self.config.niche.actif {
            let seuil_faim_voleur = self.energie_max_creature.part(0.85);
            for i in 0..n {
                if self.creatures[i].morte || self.creatures[i].energie_transportee <= Energie::ZERO
                {
                    continue;
                }
                let pos_i = self.creatures[i].corps.position;
                let r_i = self.creatures[i].corps.rayon;
                let id_i = self.creatures[i].id;
                let parent_i = self.creatures[i].parent;
                let fond_i = self.creatures[i].fondateur;
                let esp_i = self.creatures[i].espece_id;
                let classe_i = self.creatures[i].genome.classe();
                let rayon_contact = r_i + 3.5;
                self.grille_corps
                    .voisins_rangs_dans(pos_i, rayon_contact, &mut voisins);
                let mut voleur_trouve: Option<usize> = None;
                for &(_id_autre, rang_autre) in &voisins {
                    if rang_autre == u32::MAX {
                        continue;
                    }
                    let j = rang_autre as usize;
                    if j == i || j >= n {
                        continue;
                    }
                    let autre = &self.creatures[j];
                    if autre.morte
                        || autre.parent == Some(id_i)
                        || parent_i == Some(autre.id)
                        || autre.action_niche >= SEUIL_CONSTRUIRE_NID
                        || autre.energie >= seuil_faim_voleur
                    {
                        continue;
                    }
                    let non_parente =
                        autre.fondateur != fond_i || autre.energie < self.creatures[i].energie;
                    if !non_parente {
                        continue;
                    }
                    let d_max = r_i + autre.corps.rayon + 1.5;
                    if (autre.corps.position - pos_i).norme_carre() <= d_max * d_max {
                        voleur_trouve = Some(j);
                        break;
                    }
                }
                if let Some(j) = voleur_trouve {
                    let poche = self.creatures[i].energie_transportee;
                    let max_vol =
                        Energie::depuis_unites(poche.en_unites() as f32 * cfg.part_vol_poche);
                    let place =
                        (self.energie_max_creature - self.creatures[j].energie).max(Energie::ZERO);
                    let vole = max_vol.min(poche).min(place);
                    if vole > Energie::ZERO {
                        self.creatures[i].energie_transportee -= vole;
                        self.creatures[j].energie += vole;
                        self.creatures[j].bilan.gagne_plantes += vole;
                        let id_voleur = self.creatures[j].id;
                        let fm = self.creatures[i].genome.memoire_sociale;
                        if cfg.actif && fm > 0.01 {
                            self.creatures[i].memoire_sociale.enregistrer_interaction(
                                id_voleur,
                                -cfg.penalite_trahison * fm,
                                0.60 * fm,
                                cfg.capacite,
                            );
                        }
                        if self.config.cognition.neuromodulation_synaptique_active()
                            || self.config.memoire_rapide.actif
                        {
                            self.creatures[i].neuromodulateur =
                                (self.creatures[i].neuromodulateur - 0.60).max(-1.0);
                            self.creatures[j].neuromodulateur =
                                (self.creatures[j].neuromodulateur + 0.45).min(1.0);
                        }
                        if cfg.actif {
                            vols_temoins.push((pos_i, id_voleur, id_i, esp_i, fond_i, classe_i));
                        }
                    }
                }
            }
        }
        self.tampon_voisins_rangs = voisins;

        // 3. Étape 19b : jeu écologique répété (mutualisme vs parasitisme) pour V2.2b Fast Weights.
        // Tempérament indépendant de `signature_individuelle(id)`, conservation exacte `Energie(i64)`.
        if self.config.memoire_rapide.actif && self.config.memoire_rapide.ecologie_sociale_repetee {
            const PORTEE_COOP: f32 = 14.0;
            const PORTEE_PARASITE: f32 = 10.0;
            const PORTEE_COOP2: f32 = PORTEE_COOP * PORTEE_COOP;
            const PORTEE_PARASITE2: f32 = PORTEE_PARASITE * PORTEE_PARASITE;
            const REDUCTION_METABO_COOP: f32 = 0.30;
            let tribut_max = Energie::depuis_unites(1.5);
            let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);

            for c in &mut self.creatures {
                c.bonus_cooperateur_social = 0.0;
            }
            for i in 0..n {
                if self.creatures[i].morte {
                    continue;
                }
                let pos_i = self.creatures[i].corps.position;
                let id_i = self.creatures[i].id;
                self.grille_corps
                    .voisins_rangs_dans(pos_i, PORTEE_COOP, &mut voisins);

                let mut meilleur: Option<(f32, Identifiant, usize)> = None;
                for &(id_autre, rang_autre) in &voisins {
                    if rang_autre == u32::MAX || id_autre == id_i {
                        continue;
                    }
                    let j = rang_autre as usize;
                    if j == i || j >= n || self.creatures[j].morte {
                        continue;
                    }
                    let d2 = (self.creatures[j].corps.position - pos_i).norme_carre();
                    if d2 > PORTEE_COOP2 {
                        continue;
                    }
                    let remplace = match meilleur {
                        None => true,
                        Some((d2_m, id_m, _)) => {
                            d2 < d2_m - 1e-6 || ((d2 - d2_m).abs() <= 1e-6 && id_autre < id_m)
                        }
                    };
                    if remplace {
                        meilleur = Some((d2, id_autre, j));
                    }
                }

                if let Some((d2, id_autre, j)) = meilleur {
                    if crate::memoire_rapide::est_cooperateur_social(id_autre) {
                        self.creatures[i].bonus_cooperateur_social = REDUCTION_METABO_COOP;
                        self.creatures[i].neuromodulateur =
                            (self.creatures[i].neuromodulateur + 0.75).min(1.0);
                    } else if d2 <= PORTEE_PARASITE2 {
                        let place = (self.energie_max_creature - self.creatures[j].energie)
                            .max(Energie::ZERO);
                        let pris = tribut_max.min(self.creatures[i].energie).min(place);
                        if pris > Energie::ZERO {
                            self.creatures[i].energie -= pris;
                            self.creatures[i].bilan.perdu_morsures += pris;
                            self.creatures[j].energie += pris;
                            self.creatures[j].bilan.gagne_proies += pris;
                        }
                        self.creatures[i].neuromodulateur =
                            (self.creatures[i].neuromodulateur - 0.85).max(-1.0);
                    }
                }
            }
            self.tampon_voisins_rangs = voisins;
        }

        for (pos_v, id_vol, id_vic, esp_v, fond_v, classe_v) in vols_temoins {
            self.propager_trahison_temoins(pos_v, id_vol, id_vic, esp_v, fond_v, classe_v, 0.65);
        }
    }

    /// Enregistre directement une interaction sociale dans la mémoire d'une
    /// créature vivante (utilisé par les tests unitaires et l'épreuve causale
    /// `genofauna-lab palier2`).
    pub fn enregistrer_interaction_sociale(
        &mut self,
        id_observateur: Identifiant,
        id_autre: Identifiant,
        delta_rep: f32,
        delta_fam: f32,
    ) -> bool {
        let cap = self.config.memoire_sociale.capacite;
        if let Ok(rang) = self
            .creatures
            .binary_search_by_key(&id_observateur, |c| c.id)
        {
            self.creatures[rang]
                .memoire_sociale
                .enregistrer_interaction(id_autre, delta_rep, delta_fam, cap);
            true
        } else {
            false
        }
    }

    /// Surcharge la signature individuelle continue d'une créature (normalisée,
    /// utilisé par les tests de généralisation hors-distribution OOD V2.2).
    pub fn definir_signature_creature(
        &mut self,
        id: Identifiant,
        sig: [f32; DIM_CLE_MEMOIRE],
    ) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            self.creatures[rang].signature_individuelle = normaliser_cle(sig);
            true
        } else {
            false
        }
    }

    /// Efface la mémoire rapide (*Fast Weights*) d'une créature (ablation causale).
    pub fn effacer_memoire_rapide_creature(&mut self, id: Identifiant) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id)
            && let Some(mr) = self.creatures[rang].memoire_rapide.as_deref_mut()
        {
            mr.effacer();
            true
        } else {
            false
        }
    }

    /// Injecte directement un choc de valence interne (`neuromodulateur`) sur une
    /// créature (utilisé par les protocoles contrôlés d'interaction positive/négative).
    pub fn appliquer_valence_interne(&mut self, id: Identifiant, delta: f32) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            self.creatures[rang].neuromodulateur =
                (self.creatures[rang].neuromodulateur + delta).clamp(-1.0, 1.0);
            true
        } else {
            false
        }
    }

    /// Fixe directement la valence interne (`neuromodulateur ∈ [−1 ; +1]`) d'une
    /// créature (utilisé par les protocoles OOD pour remettre la valence à zéro
    /// entre la phase d'apprentissage et la phase de test).
    pub fn definir_valence_interne(&mut self, id: Identifiant, valeur: f32) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            self.creatures[rang].neuromodulateur = valeur.clamp(-1.0, 1.0);
            true
        } else {
            false
        }
    }

    /// Replace une créature vivante à une position et orientation exactes
    /// (utilisé par les épreuves causales contrôlées comme `palier2`).
    pub fn teleporter_creature(
        &mut self,
        id: Identifiant,
        position: Vec2,
        orientation: f32,
    ) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            self.creatures[rang].corps.position = position;
            self.creatures[rang].corps.orientation = orientation;
            self.creatures[rang].corps.vitesse = Vec2::ZERO;
            self.creatures[rang].corps.vitesse_angulaire = 0.0;
            self.grille_corps_a_jour = false;
            true
        } else {
            false
        }
    }
}
