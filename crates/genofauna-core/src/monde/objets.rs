//! Outils simples (V1) et objets physiques unifiés (V2.3 : saisie, impulsion, liaison).

use super::*;

impl Monde {
    /// Place une pierre outil libre à `position` (utilisé par les tests et `palier3`).
    pub fn placer_objet_outil(&mut self, position: Vec2) -> Identifiant {
        let id = self.nouvel_identifiant();
        self.objets.push(ObjetOutil {
            id,
            position,
            rayon: self.config.outils.rayon_pierre,
            porteur: None,
        });
        id
    }

    /// Place une coque dure contenant `energie` (prélevée exactement du
    /// réservoir ; renvoie `None` si le réservoir est insuffisant).
    pub fn placer_coque_dure(&mut self, position: Vec2, energie: Energie) -> Option<Identifiant> {
        if energie <= Energie::ZERO || self.reservoir < energie {
            return None;
        }
        self.reservoir -= energie;
        let id = self.nouvel_identifiant();
        self.coques.push(CoqueDure {
            id,
            position,
            rayon: self.config.outils.rayon_coque,
            energie,
        });
        Some(id)
    }

    /// 9 quinquies. Objets manipulables & coques dures (étape 17c — Palier 3).
    ///
    /// - Maintient le parc cible de pierres inertes (`nombre_pierres`) et de
    ///   coques dures (`nombre_coques`, prélevées exactement du réservoir) ;
    /// - Permet à toute créature de saisir/transporter/lâcher une pierre via
    ///   `action_outil` et de briser une coque dure au contact de la pierre
    ///   portée, libérant exactement `coque.energie` en 3 granules comestibles.
    pub(super) fn appliquer_outils(&mut self, dt: f32) {
        let cfg = self.config.outils.clone();
        let delai_pas = (cfg.delai_action / self.config.pas_de_temps)
            .round()
            .max(1.0) as u16;
        let hebb_actif = self.config.cognition.neuromodulation_synaptique_active()
            || self.config.memoire_rapide.actif;
        let vol_actif = self.config.vol.actif;

        // 1. Apparition des pierres inertes (0 énergie) jusqu'à `nombre_pierres`.
        while self.objets.len() < cfg.nombre_pierres {
            let pos = self.position_de_corps_au_hasard(cfg.rayon_pierre);
            let id = self.nouvel_identifiant();
            self.objets.push(ObjetOutil {
                id,
                position: pos,
                rayon: cfg.rayon_pierre,
                porteur: None,
            });
        }

        // 2. Apparition des coques dures (énergie exacte prélevée au réservoir).
        if cfg.nombre_coques > 0 && self.coques.len() < cfg.nombre_coques {
            let energie_coque = Energie::depuis_unites(cfg.energie_coque);
            // Au tout premier pas (pas 0), peuple initialement si `debit_coques > 0`.
            if self.nombre_de_pas == 0 && cfg.debit_coques > 0.0 {
                while self.coques.len() < cfg.nombre_coques && self.reservoir >= energie_coque {
                    let pos = self.position_de_corps_au_hasard(cfg.rayon_coque);
                    if self.placer_coque_dure(pos, energie_coque).is_none() {
                        break;
                    }
                }
            } else if cfg.debit_coques > 0.0 {
                self.accumulateur_coques =
                    (self.accumulateur_coques + cfg.debit_coques * dt).min(1.0);
                while self.accumulateur_coques >= 1.0
                    && self.coques.len() < cfg.nombre_coques
                    && self.reservoir >= energie_coque
                {
                    let pos = self.position_de_corps_au_hasard(cfg.rayon_coque);
                    if self.placer_coque_dure(pos, energie_coque).is_some() {
                        self.accumulateur_coques -= 1.0;
                    } else {
                        break;
                    }
                }
            }
        }

        // 3. Saisie, transport, lâcher et cassage de coques au contact.
        let mut eclats: Vec<(Vec2, Energie)> = Vec::new();
        let mut coques_a_retirer: Vec<usize> = Vec::new();

        for i in 0..self.creatures.len() {
            if self.creatures[i].morte {
                continue;
            }
            if self.creatures[i].cooldown_outil > 0 {
                self.creatures[i].cooldown_outil -= 1;
            }
            if vol_actif && self.creatures[i].hauteur_vol > crate::vol::HAUTEUR_CONTACT_VOL {
                continue;
            }
            let act = self.creatures[i].action_outil;
            let pos_c = self.creatures[i].corps.position;
            let r_c = self.creatures[i].corps.rayon;
            let ori = self.creatures[i].corps.orientation;
            let dir = Vec2::new(ori.cos(), ori.sin());
            let id_c = self.creatures[i].id;

            if let Some(id_obj) = self.creatures[i].objet_porte {
                // Met à jour la position de la pierre portée devant la bouche.
                let pos_pierre = Vec2::new(
                    (pos_c.x + dir.x * (r_c + cfg.rayon_pierre))
                        .clamp(cfg.rayon_pierre, self.config.largeur - cfg.rayon_pierre),
                    (pos_c.y + dir.y * (r_c + cfg.rayon_pierre))
                        .clamp(cfg.rayon_pierre, self.config.hauteur - cfg.rayon_pierre),
                );
                if let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj) {
                    obj.position = pos_pierre;
                } else {
                    self.creatures[i].objet_porte = None;
                    continue;
                }

                // Teste le cassage d'une coque dure au contact de la pierre portée.
                let vitesse = self.creatures[i].corps.vitesse.norme();
                if act >= cfg.seuil_frapper || vitesse > 0.5 {
                    let r_contact = cfg.rayon_pierre + cfg.rayon_coque + 0.8;
                    let r_contact2 = r_contact * r_contact;
                    let mut idx_cassee: Option<usize> = None;
                    for (idx_coq, coq) in self.coques.iter().enumerate() {
                        if coques_a_retirer.contains(&idx_coq) {
                            continue;
                        }
                        if (coq.position - pos_pierre).norme_carre() <= r_contact2 {
                            idx_cassee = Some(idx_coq);
                            break;
                        }
                    }
                    if let Some(idx_coq) = idx_cassee {
                        let coq = self.coques[idx_coq];
                        coques_a_retirer.push(idx_coq);
                        eclats.push((coq.position, coq.energie));
                        self.coques_cassees += 1;
                        self.creatures[i].cooldown_outil = delai_pas;
                        if hebb_actif {
                            self.creatures[i].neuromodulateur =
                                (self.creatures[i].neuromodulateur + 0.55).min(1.0);
                        }
                    }
                }

                // Lâcher volontaire si `action_outil < SEUIL_LACHER_OUTIL`.
                if act < SEUIL_LACHER_OUTIL && self.creatures[i].cooldown_outil == 0 {
                    if let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj) {
                        obj.porteur = None;
                    }
                    self.creatures[i].objet_porte = None;
                    self.creatures[i].cooldown_outil = delai_pas;
                }
            } else if act >= cfg.seuil_saisir && self.creatures[i].cooldown_outil == 0 {
                // Saisie d'une pierre libre à portée de bouche.
                let r_saisie = r_c + cfg.rayon_pierre + 1.5;
                let r_saisie2 = r_saisie * r_saisie;
                let mut meilleure: Option<(usize, f32)> = None;
                for (idx_o, obj) in self.objets.iter().enumerate() {
                    if obj.porteur.is_some() {
                        continue;
                    }
                    let d2 = (obj.position - pos_c).norme_carre();
                    if d2 <= r_saisie2 && meilleure.is_none_or(|(_, best)| d2 < best) {
                        meilleure = Some((idx_o, d2));
                    }
                }
                if let Some((idx_o, _)) = meilleure {
                    self.objets[idx_o].porteur = Some(id_c);
                    let id_obj = self.objets[idx_o].id;
                    self.creatures[i].objet_porte = Some(id_obj);
                    self.creatures[i].cooldown_outil = delai_pas;
                }
            }
        }

        // Retrait des coques cassées (en ordre inverse d'indice pour préserver l'ordre).
        if !coques_a_retirer.is_empty() {
            coques_a_retirer.sort_unstable();
            for idx in coques_a_retirer.into_iter().rev() {
                self.coques.remove(idx);
            }
        }

        // Libération exacte de l'énergie de chaque coque cassée en 3 granules comestibles.
        let marge = self.config.rayon_granule;
        for (pos_coq, energie_coq) in eclats {
            let total_m = energie_coq.milliemes();
            let part = total_m / 3;
            let reste = total_m - part * 3;
            let offsets = [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.1, 0.6),
                Vec2::new(-1.1, -0.6),
            ];
            for (k, off) in offsets.into_iter().enumerate() {
                let m = if k == 0 { part + reste } else { part };
                if m <= 0 {
                    continue;
                }
                let p = Vec2::new(
                    (pos_coq.x + off.x).clamp(marge, self.config.largeur - marge),
                    (pos_coq.y + off.y).clamp(marge, self.config.hauteur - marge),
                );
                self.creer_granule_complete(p, OrigineGranule::Repousse, 0, Energie(m));
            }
        }
    }

    /// 9 sexies. Physique combinatoire unifiée (`ObjetPhysique`, V2.3 — étape 18c) :
    /// préhension, impulsion vectorielle (poussée/percussion solo & coopérative),
    /// liaison/ancrage avec abri thermique et fracture en conservation exacte `Energie(i64)`.
    pub(super) fn appliquer_objets_physiques(&mut self, dt: f32) {
        let cfg = self.config.objets_physiques.clone();
        let delai_pas = (cfg.delai_action / self.config.pas_de_temps)
            .round()
            .max(1.0) as u16;
        let valence_active = self.config.cognition.neuromodulation_synaptique_active()
            || self.config.memoire_rapide.actif;
        let vol_actif = self.config.vol.actif;

        // 1. Maintien / apparition des objets légers, moyens et lourds coopératifs.
        let mut nb_legers = 0usize;
        let mut nb_moyens = 0usize;
        let mut nb_lourds = 0usize;
        for obj in &self.objets_physiques {
            if obj.masse > cfg.masse_solo_max {
                nb_lourds += 1;
            } else if obj.energie_interne > Energie::ZERO {
                nb_moyens += 1;
            } else {
                nb_legers += 1;
            }
        }
        while nb_legers < cfg.nombre_legers {
            let pos = self.position_de_corps_au_hasard(0.75);
            let id = self.nouvel_identifiant();
            self.objets_physiques.push(ObjetPhysique::leger(id, pos));
            nb_legers += 1;
        }
        let e_moy = Energie::depuis_unites(cfg.energie_objet_moyen);
        if cfg.nombre_moyens > 0 && nb_moyens < cfg.nombre_moyens && cfg.debit_moyens > 0.0 {
            if self.nombre_de_pas == 0 {
                while nb_moyens < cfg.nombre_moyens && self.reservoir >= e_moy {
                    let pos = self.position_de_corps_au_hasard(1.15);
                    if self
                        .placer_objet_physique(ObjetPhysique::moyen_energetique(0, pos, e_moy))
                        .is_some()
                    {
                        nb_moyens += 1;
                    } else {
                        break;
                    }
                }
            } else {
                self.accumulateur_obj_moyens =
                    (self.accumulateur_obj_moyens + cfg.debit_moyens * dt).min(1.0);
                while self.accumulateur_obj_moyens >= 1.0
                    && nb_moyens < cfg.nombre_moyens
                    && self.reservoir >= e_moy
                {
                    let pos = self.position_de_corps_au_hasard(1.15);
                    if self
                        .placer_objet_physique(ObjetPhysique::moyen_energetique(0, pos, e_moy))
                        .is_some()
                    {
                        self.accumulateur_obj_moyens -= 1.0;
                        nb_moyens += 1;
                    } else {
                        break;
                    }
                }
            }
        }
        let e_lourd = Energie::depuis_unites(cfg.energie_objet_lourd);
        if cfg.nombre_lourds > 0 && nb_lourds < cfg.nombre_lourds && cfg.debit_lourds > 0.0 {
            if self.nombre_de_pas == 0 {
                while nb_lourds < cfg.nombre_lourds && self.reservoir >= e_lourd {
                    let pos = self.position_de_corps_au_hasard(1.75);
                    if self
                        .placer_objet_physique(ObjetPhysique::lourd_cooperatif(0, pos, e_lourd))
                        .is_some()
                    {
                        nb_lourds += 1;
                    } else {
                        break;
                    }
                }
            } else {
                self.accumulateur_obj_lourds =
                    (self.accumulateur_obj_lourds + cfg.debit_lourds * dt).min(1.0);
                while self.accumulateur_obj_lourds >= 1.0
                    && nb_lourds < cfg.nombre_lourds
                    && self.reservoir >= e_lourd
                {
                    let pos = self.position_de_corps_au_hasard(1.75);
                    if self
                        .placer_objet_physique(ObjetPhysique::lourd_cooperatif(0, pos, e_lourd))
                        .is_some()
                    {
                        self.accumulateur_obj_lourds -= 1.0;
                        nb_lourds += 1;
                    } else {
                        break;
                    }
                }
            }
        }

        // 2. Remise à zéro des cumuls transitoires & érosion exacte des liaisons vers le réservoir.
        let erosion_pas = Energie::depuis_unites(cfg.erosion_liaison_par_s * dt);
        for obj in &mut self.objets_physiques {
            obj.impulsion_pas = Vec2::ZERO;
            obj.impact_pas = 0.0;
            obj.nb_acteurs_pas = 0;
            if obj.energie_liaison > Energie::ZERO && erosion_pas > Energie::ZERO {
                let erod = erosion_pas.min(obj.energie_liaison);
                obj.energie_liaison -= erod;
                self.reservoir += erod;
                if obj.energie_liaison <= Energie::ZERO {
                    obj.ancre = false;
                    obj.lie_a = None;
                }
            }
        }

        // 3. Actions génériques des créatures : Prehension, Impulsion, Liaison.
        let cout_liaison_e = Energie::depuis_unites(cfg.cout_liaison);
        for i in 0..self.creatures.len() {
            if self.creatures[i].morte {
                continue;
            }
            if self.creatures[i].cooldown_objet_phys > 0 {
                self.creatures[i].cooldown_objet_phys -= 1;
            }
            if vol_actif && self.creatures[i].hauteur_vol > crate::vol::HAUTEUR_CONTACT_VOL {
                continue;
            }
            let pos_c = self.creatures[i].corps.position;
            let r_c = self.creatures[i].corps.rayon;
            let ori = self.creatures[i].corps.orientation;
            let dir = Vec2::new(ori.cos(), ori.sin());
            let id_c = self.creatures[i].id;
            let act_preh = self.creatures[i].action_prehension;
            let act_imp = self.creatures[i].action_impulsion;
            let act_lia = self.creatures[i].action_liaison;
            let force_c = self.creatures[i].genome.paire_deplaceurs.force;

            // 3a. Préhension / transport / relâchement.
            let mut masse_portee = 0.0f32;
            let mut pos_outil = pos_c;
            if let Some(id_obj) = self.creatures[i].objet_physique_porte {
                if let Some(obj) = self.objets_physiques.iter_mut().find(|o| o.id == id_obj) {
                    let r_o = obj.rayon;
                    let p_o = Vec2::new(
                        (pos_c.x + dir.x * (r_c + r_o)).clamp(r_o, self.config.largeur - r_o),
                        (pos_c.y + dir.y * (r_c + r_o)).clamp(r_o, self.config.hauteur - r_o),
                    );
                    obj.position = p_o;
                    obj.vitesse = Vec2::ZERO;
                    masse_portee = obj.masse;
                    pos_outil = p_o;
                    if act_preh < SEUIL_RELACHEMENT_DEFAUT
                        && self.creatures[i].cooldown_objet_phys == 0
                    {
                        obj.porteur = None;
                        self.creatures[i].objet_physique_porte = None;
                        self.creatures[i].cooldown_objet_phys = delai_pas;
                        masse_portee = 0.0;
                    }
                } else {
                    self.creatures[i].objet_physique_porte = None;
                }
            } else if act_preh >= cfg.seuil_prehension && self.creatures[i].cooldown_objet_phys == 0
            {
                let mut meilleur: Option<(usize, f32)> = None;
                for (idx_o, obj) in self.objets_physiques.iter().enumerate() {
                    if obj.porteur.is_some() || obj.ancre || obj.masse > cfg.masse_portage_max {
                        continue;
                    }
                    let r_saisie = r_c + obj.rayon + 1.5;
                    let d2 = (obj.position - pos_c).norme_carre();
                    if d2 <= r_saisie * r_saisie && meilleur.is_none_or(|(_, best)| d2 < best) {
                        meilleur = Some((idx_o, d2));
                    }
                }
                if let Some((idx_o, _)) = meilleur {
                    self.objets_physiques[idx_o].porteur = Some(id_c);
                    self.objets_physiques[idx_o].vitesse = Vec2::ZERO;
                    let id_obj = self.objets_physiques[idx_o].id;
                    masse_portee = self.objets_physiques[idx_o].masse;
                    pos_outil = self.objets_physiques[idx_o].position;
                    self.creatures[i].objet_physique_porte = Some(id_obj);
                    self.creatures[i].cooldown_objet_phys = delai_pas;
                }
            }

            // 3b. Impulsion vectorielle (poussée & percussion cinétique solo ou coopérative).
            // Cône frontal obligatoire (`±60°`, `cos ≥ 0,5`) : une créature qui tourne le dos
            // (ou présente le flanc hors cône) à un objet ne peut pas le percuter ni le pousser.
            const COS_CONE_IMPULSION: f32 = 0.5;
            if act_imp >= cfg.seuil_impulsion {
                let mut cible: Option<(usize, f32)> = None;
                let id_porte = self.creatures[i].objet_physique_porte;
                for (idx_o, obj) in self.objets_physiques.iter().enumerate() {
                    if obj.porteur.is_some() || Some(obj.id) == id_porte {
                        continue;
                    }
                    let vers = obj.position - pos_c;
                    let d2_c = vers.norme_carre();
                    let dist_c = d2_c.sqrt();
                    if dist_c > 1e-6 && vers.produit_scalaire(dir) < COS_CONE_IMPULSION * dist_c {
                        continue;
                    }
                    let r_contact = r_c + obj.rayon + 2.0;
                    let d2_o = (obj.position - pos_outil).norme_carre();
                    let d2 = d2_c.min(d2_o);
                    if d2 <= r_contact * r_contact && cible.is_none_or(|(_, best)| d2 < best) {
                        cible = Some((idx_o, d2));
                    }
                }
                if let Some((idx_o, _)) = cible {
                    let cout_imp = Energie::depuis_unites(cfg.cout_impulsion * act_imp * dt);
                    let preleve = cout_imp.min(self.creatures[i].energie);
                    self.creatures[i].energie -= preleve;
                    self.reservoir += preleve;
                    if preleve > Energie::ZERO {
                        let f_poussee = act_imp * (0.95 + 0.15 * force_c);
                        // Sans outil : 0,65 (< dureté 0,85 moyenne, < 1,85 lourde).
                        // Avec outil léger (masse 1,0) : 1,35 (> 0,85 moyenne, < 1,85 lourde).
                        // 2 acteurs (ex. 1 outil + 1 pousseur = 2,00 > 1,85) → fracture coopérative !
                        let impact = if masse_portee > 0.0 {
                            act_imp * (0.65 + 0.70 * masse_portee.min(2.0))
                        } else {
                            act_imp * 0.65
                        };
                        let obj = &mut self.objets_physiques[idx_o];
                        obj.impulsion_pas += dir * f_poussee;
                        obj.impact_pas += impact;
                        obj.nb_acteurs_pas = obj.nb_acteurs_pas.saturating_add(1);
                    }
                }
            }

            // 3c. Liaison / ancrage physique (abris thermiques & barricades sans règle dédiée).
            if act_lia >= cfg.seuil_liaison
                && self.creatures[i].cooldown_objet_phys == 0
                && cout_liaison_e > Energie::ZERO
                && self.creatures[i].energie > cout_liaison_e
            {
                let id_porte = self.creatures[i].objet_physique_porte;
                let mut cible_lia: Option<(usize, f32)> = None;
                for (idx_o, obj) in self.objets_physiques.iter().enumerate() {
                    if obj.porteur.is_some() || Some(obj.id) == id_porte {
                        continue;
                    }
                    if obj.ancre && obj.energie_liaison >= cout_liaison_e {
                        continue;
                    }
                    let r_contact = r_c + obj.rayon + 2.0;
                    let d2 = (obj.position - pos_c).norme_carre();
                    if d2 <= r_contact * r_contact && cible_lia.is_none_or(|(_, best)| d2 < best) {
                        cible_lia = Some((idx_o, d2));
                    }
                }
                if let Some((idx_o, _)) = cible_lia {
                    let pos_o = self.objets_physiques[idx_o].position;
                    let id_o = self.objets_physiques[idx_o].id;
                    let r_lia2 = cfg.portee_liaison * cfg.portee_liaison;
                    let voisin_id = self
                        .objets_physiques
                        .iter()
                        .filter(|o| {
                            o.id != id_o
                                && o.porteur.is_none()
                                && (o.position - pos_o).norme_carre() <= r_lia2
                        })
                        .min_by(|a, b| {
                            (a.position - pos_o)
                                .norme_carre()
                                .total_cmp(&(b.position - pos_o).norme_carre())
                                .then_with(|| a.id.cmp(&b.id))
                        })
                        .map(|o| o.id);

                    self.creatures[i].energie -= cout_liaison_e;
                    let obj = &mut self.objets_physiques[idx_o];
                    obj.energie_liaison += cout_liaison_e;
                    obj.ancre = true;
                    obj.vitesse = Vec2::ZERO;
                    if voisin_id.is_some() {
                        obj.lie_a = voisin_id;
                    }
                    self.objets_lies += 1;
                    self.creatures[i].cooldown_objet_phys = delai_pas;
                }
            }
        }

        // 4. Intégration de la physique des objets (friction statique, glissement, fracture).
        let amort = (-cfg.amortissement_vitesse * dt).exp();
        let l_monde = self.config.largeur;
        let h_monde = self.config.hauteur;
        let mut fractures: Vec<(usize, Vec2, Energie, Energie, bool)> = Vec::new();

        for (idx_o, obj) in self.objets_physiques.iter_mut().enumerate() {
            if obj.porteur.is_some() {
                continue;
            }
            if !obj.ancre {
                let f_norm = obj.impulsion_pas.norme();
                let f_fric = cfg.friction_statique * obj.masse;
                if f_norm > f_fric && f_norm > 1e-6 {
                    let f_net = obj.impulsion_pas * ((f_norm - f_fric) / f_norm);
                    obj.vitesse += f_net * (dt * 12.0 / obj.masse.max(0.25));
                }
                if obj.vitesse.norme_carre() > 1e-8 {
                    obj.position += obj.vitesse * dt;
                    let r = obj.rayon;
                    if obj.position.x < r {
                        obj.position.x = r;
                        obj.vitesse.x = obj.vitesse.x.abs() * 0.3;
                    } else if obj.position.x > l_monde - r {
                        obj.position.x = l_monde - r;
                        obj.vitesse.x = -obj.vitesse.x.abs() * 0.3;
                    }
                    if obj.position.y < r {
                        obj.position.y = r;
                        obj.vitesse.y = obj.vitesse.y.abs() * 0.3;
                    } else if obj.position.y > h_monde - r {
                        obj.position.y = h_monde - r;
                        obj.vitesse.y = -obj.vitesse.y.abs() * 0.3;
                    }
                    obj.vitesse = obj.vitesse * amort;
                    if obj.vitesse.norme_carre() < 1e-6 {
                        obj.vitesse = Vec2::ZERO;
                    }
                }
            }
            if obj.impact_pas > obj.durete {
                let degats = (obj.impact_pas - obj.durete) * dt * 2.2;
                obj.integrite = (obj.integrite - degats).max(0.0);
                if obj.integrite <= 0.0 && (obj.energie_interne > Energie::ZERO || obj.durete < 4.5)
                {
                    let est_coop = obj.nb_acteurs_pas >= 2 || obj.masse > cfg.masse_solo_max;
                    fractures.push((
                        idx_o,
                        obj.position,
                        obj.energie_interne,
                        obj.energie_liaison,
                        est_coop,
                    ));
                }
            }
        }

        // Retrait des objets fracturés (ordre décroissant) + libération exacte d'énergie.
        if !fractures.is_empty() {
            let marge = self.config.rayon_granule;
            for (idx_o, pos_f, e_int, e_lia, est_coop) in fractures.into_iter().rev() {
                self.objets_physiques.remove(idx_o);
                self.reservoir += e_lia;
                self.objets_fractures += 1;
                if est_coop {
                    self.objets_fractures_coop += 1;
                }
                if e_int > Energie::ZERO {
                    let total_m = e_int.milliemes();
                    let part = total_m / 4;
                    let reste = total_m - part * 4;
                    let offsets = [
                        Vec2::new(0.8, 0.5),
                        Vec2::new(-0.8, 0.5),
                        Vec2::new(0.8, -0.5),
                        Vec2::new(-0.8, -0.5),
                    ];
                    for (k, off) in offsets.into_iter().enumerate() {
                        let m = if k == 0 { part + reste } else { part };
                        if m <= 0 {
                            continue;
                        }
                        let p = Vec2::new(
                            (pos_f.x + off.x).clamp(marge, l_monde - marge),
                            (pos_f.y + off.y).clamp(marge, h_monde - marge),
                        );
                        self.creer_granule_complete(p, OrigineGranule::Repousse, 0, Energie(m));
                    }
                }
                if valence_active {
                    let r_rew2 = 6.0 * 6.0;
                    for c in &mut self.creatures {
                        if !c.morte && (c.corps.position - pos_f).norme_carre() <= r_rew2 {
                            c.neuromodulateur = (c.neuromodulateur + 0.55).min(1.0);
                        }
                    }
                }
            }
        }
    }
}
