//! Perception sensorielle, états internes, mémoire rapide et décision neuronale.

use super::*;

impl Monde {
    /// 2 et 3. Perception + évaluation des cerveaux fusionnées en une seule
    ///         passe par créature : garde `entrees` chaud en cache L1 et divise
    ///         par deux les synchronisations `rayon` en mode parallèle.
    pub(super) fn percevoir_et_decider(&mut self, tous_canaux: bool) {
        let nombre_canaux = self.config.nombre_canaux();
        let social_actif = self.config.social.actif;
        let dt_pas = self.config.pas_de_temps;
        if self.granules_vue_sale {
            self.grille_granules_vue.reconstruire(
                self.granules
                    .iter()
                    .filter(|g| !g.retiree)
                    .map(|g| (g.position, g.espece)),
            );
            self.granules_vue_sale = false;
        }
        let mut apercus = std::mem::take(&mut self.tampon_apercus);
        apercus.clear();
        if (self.config.predation.actif
            || self.config.memoire_sociale.actif
            || self.config.memoire_rapide.actif)
            && !self.grille_corps_a_jour
        {
            self.reconstruire_grille_corps();
        }
        let mut rayon_max_arme = 0.0f32;
        if self.config.predation.actif {
            let cognition_actif = self.config.cognition.actif;
            let cognition = &self.config.cognition;
            let niche_actif_vis = self.config.niche.actif;
            let dissim_nid = self.config.niche.dissimulation_nid;
            apercus.extend(self.creatures.iter().map(|c| {
                let arme = c.genome.machoire.is_some();
                if arme && c.corps.rayon > rayon_max_arme {
                    rayon_max_arme = c.corps.rayon;
                }
                let mut vis = if cognition_actif && c.genome.camouflage > 0.0 {
                    cognition.facteur_visibilite(c.genome.camouflage, c.corps.vitesse.norme())
                } else {
                    1.0
                };
                if niche_actif_vis && c.abri_nid > 0.0 {
                    vis *= (1.0 - dissim_nid * c.abri_nid).clamp(0.05, 1.0);
                }
                Apercu {
                    id: c.id,
                    rayon: c.corps.rayon,
                    arme,
                    lignee: c.fondateur,
                    classe: c.genome.classe(),
                    cri: c.cri,
                    facteur_visibilite: vis,
                }
            }));
            self.grille_armes.reconstruire(
                0.0,
                self.creatures
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.genome.machoire.is_some())
                    .map(|(rang, c)| {
                        (
                            c.corps.position,
                            EntreeCorps {
                                id: c.id,
                                position: c.corps.position,
                                rayon: c.corps.rayon,
                                rang: rang as u32,
                            },
                        )
                    }),
            );
            if social_actif && self.config.social.portee_cri > 0.0 {
                self.grille_crieurs.reconstruire(
                    0.0,
                    self.creatures
                        .iter()
                        .filter(|c| c.cri > crate::social::SEUIL_CRI_ACOUSTIQUE)
                        .map(|c| {
                            (
                                c.corps.position,
                                Crieur {
                                    id: c.id,
                                    position: c.corps.position,
                                    cri: c.cri,
                                    classe: c.genome.classe(),
                                },
                            )
                        }),
                );
            }
        }
        let predation = &self.config.predation;
        let social = &self.config.social;
        let cognition = &self.config.cognition;
        let portee_cri = social.portee_cri;
        let vie_interieure_actif = self.config.vie_interieure.actif;
        let facteur_peur = if vie_interieure_actif {
            (-self.config.pas_de_temps / self.config.vie_interieure.duree_peur).exp()
        } else {
            0.0
        };
        let inv_energie_max = 1.0 / (self.energie_max_creature.milliemes().max(1) as f32);
        let jour_actif = self.config.climat.duree_jour > 0.0;
        let lumiere = if jour_actif {
            self.config.climat.lumiere(self.temps_simule())
        } else {
            1.0
        };
        let climat = &self.config.climat;
        let flore_actif = self.config.flore.actif;
        let poids_olfaction = if self.config.ecologie.actif && self.config.ecologie.olfaction_active
        {
            self.config.ecologie.poids_olfaction
        } else {
            0.0
        };
        let odeurs = self.odeurs.as_ref();
        let vol = &self.config.vol;
        let niche = &self.config.niche;
        let niche_actif = niche.actif;
        let culture = &self.config.culture;
        let culture_actif = culture.actif;
        let memoire_sociale_cfg = &self.config.memoire_sociale;
        let memoire_sociale_actif = memoire_sociale_cfg.actif;
        let outils_cfg = &self.config.outils;
        let outils_actif = outils_cfg.actif;
        let memoire_rapide_cfg = &self.config.memoire_rapide;
        let memoire_rapide_actif = memoire_rapide_cfg.actif;
        let objets_phys_cfg = &self.config.objets_physiques;
        let objets_phys_actif = objets_phys_cfg.actif;
        let signatures_par_rang: Vec<[f32; DIM_CLE_MEMOIRE]> = if memoire_rapide_actif {
            self.creatures
                .iter()
                .map(|c| c.signature_individuelle)
                .collect()
        } else {
            Vec::new()
        };
        let spectre_vocal_actif = culture_actif && culture.spectre_vocal_actif;
        let observation_active = culture_actif && culture.observation_comportementale;
        let actions_observables: Vec<ActionObservable> = if observation_active {
            self.creatures
                .iter()
                .map(|c| {
                    let portage = if c.objet_physique_porte.is_some()
                        || c.objet_porte.is_some()
                        || c.energie_transportee > Energie::ZERO
                    {
                        1.0
                    } else {
                        0.0
                    };
                    let impulsion = c.action_impulsion.max(c.action_outil).max(c.action_liaison);
                    let vocale = c
                        .signal_a
                        .max(c.signal_b)
                        .max(c.bandes_vocales[0])
                        .max(c.bandes_vocales[1])
                        .max(c.bandes_vocales[2]);
                    ActionObservable {
                        portage,
                        impulsion,
                        vocale,
                        valence: c.neuromodulateur,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        if objets_phys_actif {
            self.objets_physiques_soa
                .reconstruire(&self.objets_physiques, objets_phys_cfg);
        }
        let a_objet_ancre_liaison = objets_phys_actif
            && objets_phys_cfg.rayon_abri_liaison > 0.0
            && self
                .objets_physiques
                .iter()
                .any(|o| o.ancre && o.porteur.is_none() && o.energie_liaison > Energie::ZERO);
        if culture_actif && culture.portee_signal > 0.0 {
            self.grille_emetteurs.reconstruire(
                0.0,
                self.creatures
                    .iter()
                    .filter(|c| {
                        c.signal_a >= SEUIL_SIGNAL_VOCAL
                            || c.signal_b >= SEUIL_SIGNAL_VOCAL
                            || (spectre_vocal_actif && c.bandes_vocales.iter().any(|&v| v >= 0.10))
                    })
                    .map(|c| {
                        (
                            c.corps.position,
                            EmetteurSignal {
                                id: c.id,
                                position: c.corps.position,
                                signal_a: c.signal_a,
                                signal_b: c.signal_b,
                                bandes_vocales: c.bandes_vocales,
                                espece_id: c.espece_id,
                                classe: c.genome.classe(),
                            },
                        )
                    }),
            );
        }
        let idx_sortie_niche = 2 + usize::from(social_actif);
        let idx_sortie_signal_a = idx_sortie_niche + usize::from(niche_actif);
        let idx_sortie_outil = idx_sortie_signal_a + culture.sorties_supplementaires();
        let idx_sortie_mem_rap = idx_sortie_outil + usize::from(outils_actif);
        let idx_sortie_obj_phys = idx_sortie_mem_rap + if memoire_rapide_actif { 3 } else { 0 };
        let signatures_ref = signatures_par_rang.as_slice();
        let actions_obs_ref = actions_observables.as_slice();
        let nids_ref = self.nids.as_slice();
        let objets_ref = self.objets.as_slice();
        let coques_ref = self.coques.as_slice();
        let objets_phys_ref = self.objets_physiques.as_slice();
        let objets_phys_soa = &self.objets_physiques_soa;
        let grille_emetteurs = &self.grille_emetteurs;
        let grille_granules = &self.grille_granules_vue;
        let grille_corps = &self.grille_corps;
        let grille_armes = &self.grille_armes;
        let apercus_ref = apercus.as_slice();
        let grille_crieurs = &self.grille_crieurs;

        let percevoir_et_decider_une = |tampon: &mut Vec<f32>, creature: &mut Creature| {
            // --- Phase 2 : perception ---
            if vie_interieure_actif {
                creature.faim =
                    (1.0 - creature.energie.milliemes() as f32 * inv_energie_max).clamp(0.0, 1.0);
                creature.peur *= facteur_peur;
            }
            let (masque, masque_conn): (u128, u128) = if tous_canaux {
                (u128::MAX, u128::MAX)
            } else {
                match &creature.pilote {
                    Pilote::Cerveau(cerveau) => (
                        cerveau.masque_entrees_lues(),
                        cerveau.masque_entrees_connectees(),
                    ),
                    Pilote::Hasard => (0, 0),
                }
            };
            let peut_etre_mordue = rayon_max_arme > 0.0
                && creature.corps.rayon <= rayon_max_arme * predation.rapport_taille_max;
            let besoin_danger_peur = vie_interieure_actif && nombre_canaux >= 3 && peut_etre_mordue;
            let ori_corps = creature.corps.orientation;
            let (sin_corps, cos_corps) =
                if masque != 0 || masque_conn != 0 || besoin_danger_peur || culture_actif {
                    ori_corps.sin_cos()
                } else {
                    (0.0, 1.0)
                };
            if masque == 0 && masque_conn == 0 && !besoin_danger_peur {
                if vie_interieure_actif {
                    let base = creature.yeux_precalcules.len() * nombre_canaux;
                    creature.entrees[base] = creature.faim;
                    creature.entrees[base + 1] = creature.peur;
                    creature.entrees[base + 2] = creature.fatigue;
                }
            } else {
                let (moi, mon_rayon, ma_lignee, ma_classe) = (
                    creature.id,
                    creature.corps.rayon,
                    creature.fondateur,
                    creature.genome.classe(),
                );
                let pos_corps = creature.corps.position;
                let mut facteur_portee = if jour_actif {
                    climat.facteur_vue(lumiere, creature.genome.vision_nocturne)
                } else {
                    1.0
                };
                if vol.actif && creature.hauteur_vol > 0.1 {
                    facteur_portee *= vol.facteur_vue(creature.hauteur_vol);
                }
                let valences = if flore_actif {
                    creature.memoire_delta.valences()
                } else {
                    [0.0; 4]
                };
                let a_aversion = flore_actif && valences.iter().any(|&v| v < -0.05);
                let est_lu = |idx: usize| idx >= 128 || (masque & (1u128 << idx)) != 0;
                let est_connecte = |idx: usize| idx >= 128 || (masque_conn & (1u128 << idx)) != 0;

                for (numero_oeil, pre) in creature.yeux_precalcules.iter().enumerate() {
                    let idx_nour = numero_entree(numero_oeil, 0, nombre_canaux);
                    let lire_nour = est_lu(idx_nour);
                    let (lire_proie, lire_danger_cerveau, lire_danger_corps, lire_allie) =
                        if nombre_canaux >= 3 {
                            let ldc = est_connecte(numero_entree(numero_oeil, 2, nombre_canaux));
                            (
                                est_lu(numero_entree(numero_oeil, 1, nombre_canaux)),
                                ldc,
                                ldc || besoin_danger_peur,
                                nombre_canaux >= 4
                                    && est_lu(numero_entree(numero_oeil, 3, nombre_canaux)),
                            )
                        } else {
                            (false, false, false, false)
                        };
                    if !lire_nour && !lire_proie && !lire_danger_corps && !lire_allie {
                        continue;
                    }

                    let oeil_rapide = OeilRapide::depuis_precalcule_echelle(
                        pre,
                        pos_corps,
                        ori_corps,
                        sin_corps,
                        cos_corps,
                        facteur_portee,
                    );
                    // L'inversion Y (`inverser_y = true`) a été identifiée en 19g-1 comme
                    // modifiant l'empreinte sur `etape19f` (ac7f72903c414a5e vs 41523cb7bc646f58) :
                    // maintenue à `false` pour préserver le déterminisme bit-à-bit exact.
                    let inverser_y = false;

                    let mut intensite_toxine = 0.0f32;
                    if !flore_actif {
                        if lire_nour {
                            let mut intensite_nourriture = 0.0f32;
                            grille_granules.parcourir_tranches_boite(
                                oeil_rapide.min,
                                oeil_rapide.max,
                                inverser_y,
                                |xs, ys, _| {
                                    intensite_nourriture = oeil_rapide
                                        .meilleure_visibilite_tranche(xs, ys, intensite_nourriture);
                                },
                            );
                            creature.entrees[idx_nour] = intensite_nourriture;
                        }
                    } else if lire_nour || (lire_danger_cerveau && a_aversion) {
                        let mut intensite_nourriture = 0.0f32;
                        grille_granules.parcourir_tranches_boite(
                            oeil_rapide.min,
                            oeil_rapide.max,
                            inverser_y,
                            |xs, ys, esps| {
                                oeil_rapide.meilleure_visibilite_flore_tranche(
                                    xs,
                                    ys,
                                    esps,
                                    &valences,
                                    lire_nour,
                                    lire_danger_cerveau,
                                    &mut intensite_nourriture,
                                    &mut intensite_toxine,
                                );
                            },
                        );
                        if lire_nour {
                            creature.entrees[idx_nour] = intensite_nourriture;
                        }
                    }

                    if lire_proie || lire_danger_corps || lire_allie {
                        let mut intensite_proie = 0.0f32;
                        let mut intensite_danger = 0.0f32;
                        let mut intensite_allie = 0.0f32;
                        // Si seule la détection de danger/peur est requise, ne
                        // parcourt que les créatures armées (`grille_armes`).
                        let grille_scan = if !lire_proie && !lire_allie {
                            grille_armes
                        } else {
                            grille_corps
                        };
                        grille_scan.parcourir_boite(oeil_rapide.min, oeil_rapide.max, |entree| {
                            let rang = entree.rang;
                            if rang == u32::MAX || entree.id == moi {
                                return; // une bille ou soi-même
                            }
                            if !oeil_rapide.dans_cone_rapide(entree.position) {
                                return;
                            }
                            let a = &apercus_ref[rang as usize];
                            let est_proie = lire_proie
                                && predation.peut_mordre(
                                    mon_rayon, ma_lignee, ma_classe, a.rayon, a.lignee, a.classe,
                                );
                            let est_danger = lire_danger_corps
                                && a.arme
                                && predation.peut_mordre(
                                    a.rayon, a.lignee, a.classe, mon_rayon, ma_lignee, ma_classe,
                                );
                            let est_allie = lire_allie && a.classe == ma_classe;
                            let f_vis = a.facteur_visibilite;
                            if f_vis == 1.0 {
                                if est_proie && est_danger {
                                    let seuil = intensite_proie.min(intensite_danger);
                                    let vis =
                                        oeil_rapide.visibilite_si_mieux(entree.position, seuil);
                                    if vis > seuil {
                                        intensite_proie = intensite_proie.max(vis);
                                        intensite_danger = intensite_danger.max(vis);
                                    }
                                } else if est_proie {
                                    intensite_proie = oeil_rapide
                                        .visibilite_si_mieux(entree.position, intensite_proie);
                                } else if est_danger {
                                    intensite_danger = oeil_rapide
                                        .visibilite_si_mieux(entree.position, intensite_danger);
                                }
                            } else if (est_proie || est_danger) && f_vis > 0.0 {
                                let seuil_eff = if est_proie && est_danger {
                                    intensite_proie.min(intensite_danger)
                                } else if est_proie {
                                    intensite_proie
                                } else {
                                    intensite_danger
                                };
                                let vis_brut = oeil_rapide
                                    .visibilite_si_au_dessus(entree.position, seuil_eff / f_vis);
                                if vis_brut > 0.0 {
                                    let vis = vis_brut * f_vis;
                                    if est_proie && vis > intensite_proie {
                                        intensite_proie = vis;
                                    }
                                    if est_danger && vis > intensite_danger {
                                        intensite_danger = vis;
                                    }
                                }
                            }
                            if est_allie {
                                let mult = social.intensite_signal_visuel(a.cri);
                                if mult > 0.0 {
                                    let vis = oeil_rapide.visibilite_si_mieux(
                                        entree.position,
                                        intensite_allie / mult,
                                    );
                                    let eff = vis * mult;
                                    if eff > intensite_allie {
                                        intensite_allie = eff;
                                    }
                                }
                            }
                        });
                        if lire_allie && portee_cri > 0.0 && !grille_crieurs.est_vide() {
                            let facteur_cri = portee_cri / pre.portee.max(1e-4);
                            let oeil_cri_rapide = OeilRapide::depuis_precalcule_echelle(
                                pre,
                                pos_corps,
                                ori_corps,
                                sin_corps,
                                cos_corps,
                                facteur_cri,
                            );
                            grille_crieurs.parcourir_boite(
                                oeil_cri_rapide.min,
                                oeil_cri_rapide.max,
                                |c| {
                                    if c.id == moi
                                        || c.classe != ma_classe
                                        || c.cri <= intensite_allie
                                    {
                                        return;
                                    }
                                    let vis = oeil_cri_rapide.visibilite_si_au_dessus(
                                        c.position,
                                        intensite_allie / c.cri,
                                    );
                                    if vis > 0.0 {
                                        let eff = vis * c.cri;
                                        if eff > intensite_allie {
                                            intensite_allie = eff;
                                        }
                                    }
                                },
                            );
                        }
                        if lire_proie {
                            let mut val_proie = intensite_proie;
                            // Olfaction stéréo : uniquement quand aucune proie n'est vue par cet œil
                            // (ne masque jamais la vision) ; sonde devant l'œil le long de son axe.
                            if val_proie == 0.0
                                && let Some(od) = odeurs
                                && poids_olfaction > 0.0
                                && ma_classe != Classe::Herbivore
                            {
                                let pt = oeil_rapide.oeil.position
                                    + oeil_rapide.direction_unitaire()
                                        * (oeil_rapide.oeil.portee * 0.75);
                                val_proie = od.sentir_proie_bilineaire(pt) * poids_olfaction;
                            }
                            creature.entrees[numero_entree(numero_oeil, 1, nombre_canaux)] =
                                val_proie;
                        }
                        if lire_danger_cerveau {
                            let mut val_danger = intensite_danger.max(intensite_toxine);
                            if val_danger == 0.0
                                && let Some(od) = odeurs
                                && poids_olfaction > 0.0
                                && ma_classe == Classe::Herbivore
                            {
                                let pt = oeil_rapide.oeil.position
                                    + oeil_rapide.direction_unitaire()
                                        * (oeil_rapide.oeil.portee * 0.75);
                                val_danger = od.sentir_danger_bilineaire(pt) * poids_olfaction;
                            }
                            creature.entrees[numero_entree(numero_oeil, 2, nombre_canaux)] =
                                val_danger;
                        }
                        if lire_danger_corps
                            && vie_interieure_actif
                            && intensite_danger > creature.peur
                        {
                            creature.peur = intensite_danger;
                        }
                        if lire_allie {
                            creature.entrees[numero_entree(numero_oeil, 3, nombre_canaux)] =
                                intensite_allie;
                        }
                    }
                }

                if vie_interieure_actif {
                    let base = creature.yeux_precalcules.len() * nombre_canaux;
                    creature.entrees[base] = creature.faim;
                    creature.entrees[base + 1] = creature.peur;
                    creature.entrees[base + 2] = creature.fatigue;
                }
            }
            let base_niche = creature.yeux_precalcules.len() * nombre_canaux
                + usize::from(vie_interieure_actif) * 3;
            if niche_actif {
                let (abri, cap) = percevoir_nids_allies(
                    nids_ref,
                    creature.corps.position,
                    creature.corps.orientation,
                    creature.espece_id,
                    creature.fondateur,
                    niche,
                );
                creature.abri_nid = abri;
                creature.entrees[base_niche] = (creature.energie_transportee.en_unites() as f32
                    / niche.energie_transport_max)
                    .clamp(0.0, 1.0);
                creature.entrees[base_niche + 1] = abri;
                creature.entrees[base_niche + 2] = cap;
            }
            if culture_actif {
                let base_culture = base_niche + usize::from(niche_actif) * 3;
                if culture.audition_stereo {
                    let (ea, eb, cap_s, ea_g, ea_d, eb_g, eb_d) = percevoir_signaux_stereo_grille(
                        grille_emetteurs,
                        creature.id,
                        creature.corps.position,
                        ori_corps,
                        sin_corps,
                        cos_corps,
                        creature.espece_id,
                        creature.genome.classe(),
                        culture,
                    );
                    creature.ecoute_a = ea;
                    creature.ecoute_b = eb;
                    creature.entrees[base_culture] = ea;
                    creature.entrees[base_culture + 1] = eb;
                    creature.entrees[base_culture + 2] = cap_s;
                    creature.entrees[base_culture + 3] = ea_g;
                    creature.entrees[base_culture + 4] = ea_d;
                    creature.entrees[base_culture + 5] = eb_g;
                    creature.entrees[base_culture + 6] = eb_d;
                } else {
                    let (ea, eb, cap_s) = percevoir_signaux_allies_grille(
                        grille_emetteurs,
                        creature.id,
                        creature.corps.position,
                        ori_corps,
                        creature.espece_id,
                        creature.genome.classe(),
                        culture,
                    );
                    creature.ecoute_a = ea;
                    creature.ecoute_b = eb;
                    creature.entrees[base_culture] = ea;
                    creature.entrees[base_culture + 1] = eb;
                    creature.entrees[base_culture + 2] = cap_s;
                }
                let base_spectre = base_culture + if culture.audition_stereo { 7 } else { 3 };
                if spectre_vocal_actif {
                    let spectre_lu = tous_canaux
                        || base_spectre + 6 > 128
                        || (masque_conn & (((1u128 << 6) - 1) << base_spectre)) != 0;
                    if spectre_lu {
                        let spec = percevoir_spectre_vocal_stereo_grille(
                            grille_emetteurs,
                            creature.id,
                            creature.corps.position,
                            sin_corps,
                            cos_corps,
                            creature.espece_id,
                            creature.genome.classe(),
                            culture,
                        );
                        creature.entrees[base_spectre..base_spectre + 6].copy_from_slice(&spec);
                    } else {
                        creature.entrees[base_spectre..base_spectre + 6].fill(0.0);
                    }
                }
                if observation_active {
                    let base_obs = base_spectre + if spectre_vocal_actif { 6 } else { 0 };
                    let obs_lu = tous_canaux
                        || base_obs + 4 > 128
                        || (masque_conn & (((1u128 << 4) - 1) << base_obs)) != 0;
                    if obs_lu {
                        let obs = percevoir_observation_comportementale(
                            creature.id,
                            creature.corps.position,
                            grille_corps,
                            actions_obs_ref,
                            culture,
                        );
                        creature.entrees[base_obs..base_obs + 4].copy_from_slice(&obs);
                    } else {
                        creature.entrees[base_obs..base_obs + 4].fill(0.0);
                    }
                }
            }
            if memoire_sociale_actif {
                let base_mem_soc =
                    base_niche + usize::from(niche_actif) * 3 + culture.entrees_supplementaires();
                if memoire_sociale_cfg.perception_stereo {
                    let (rep, fam, rep_g, rep_d) = percevoir_memoire_sociale_stereo_grille(
                        grille_corps,
                        &creature.memoire_sociale,
                        creature.id,
                        creature.corps.position,
                        sin_corps,
                        cos_corps,
                        memoire_sociale_cfg,
                    );
                    creature.reputation_proche = rep;
                    creature.familiarite_proche = fam;
                    creature.entrees[base_mem_soc] = rep;
                    creature.entrees[base_mem_soc + 1] = fam;
                    creature.entrees[base_mem_soc + 2] = rep_g;
                    creature.entrees[base_mem_soc + 3] = rep_d;
                } else {
                    let (rep, fam) = percevoir_memoire_sociale_grille(
                        grille_corps,
                        &creature.memoire_sociale,
                        creature.id,
                        creature.corps.position,
                        memoire_sociale_cfg,
                    );
                    creature.reputation_proche = rep;
                    creature.familiarite_proche = fam;
                    creature.entrees[base_mem_soc] = rep;
                    creature.entrees[base_mem_soc + 1] = fam;
                }
            }
            if outils_actif {
                let base_outils = base_niche
                    + usize::from(niche_actif) * 3
                    + culture.entrees_supplementaires()
                    + memoire_sociale_cfg.entrees_supplementaires();
                if outils_cfg.perception_stereo {
                    let (porte, cap_o, cap_c, outil_g, outil_d, coque_g, coque_d) =
                        percevoir_outils_stereo(
                            objets_ref,
                            coques_ref,
                            creature.corps.position,
                            ori_corps,
                            sin_corps,
                            cos_corps,
                            creature.objet_porte.is_some(),
                            outils_cfg,
                        );
                    creature.entrees[base_outils] = porte;
                    creature.entrees[base_outils + 1] = cap_o;
                    creature.entrees[base_outils + 2] = cap_c;
                    creature.entrees[base_outils + 3] = outil_g;
                    creature.entrees[base_outils + 4] = outil_d;
                    creature.entrees[base_outils + 5] = coque_g;
                    creature.entrees[base_outils + 6] = coque_d;
                } else {
                    let (porte, cap_o, cap_c) = percevoir_outils(
                        objets_ref,
                        coques_ref,
                        creature.corps.position,
                        creature.corps.orientation,
                        creature.objet_porte.is_some(),
                        outils_cfg,
                    );
                    creature.entrees[base_outils] = porte;
                    creature.entrees[base_outils + 1] = cap_o;
                    creature.entrees[base_outils + 2] = cap_c;
                }
            }
            if memoire_rapide_actif {
                let base_mr = base_niche
                    + usize::from(niche_actif) * 3
                    + culture.entrees_supplementaires()
                    + memoire_sociale_cfg.entrees_supplementaires()
                    + outils_cfg.entrees_supplementaires();
                let perc = if let Some(mr) = creature.memoire_rapide.as_deref() {
                    percevoir_memoire_rapide(
                        creature.id,
                        creature.corps.position,
                        ori_corps,
                        mr,
                        grille_corps,
                        signatures_ref,
                        memoire_rapide_cfg,
                    )
                } else {
                    crate::memoire_rapide::PerceptionMemoireRapide::default()
                };
                creature.derniere_signature_vue = perc.signature;
                creature.entrees[base_mr] = perc.signature[0];
                creature.entrees[base_mr + 1] = perc.signature[1];
                creature.entrees[base_mr + 2] = perc.signature[2];
                creature.entrees[base_mr + 3] = perc.valeur_lue[0];
                creature.entrees[base_mr + 4] = perc.valeur_lue[1];
                creature.entrees[base_mr + 5] = perc.confiance;
                creature.entrees[base_mr + 6] = perc.memoire_gauche;
                creature.entrees[base_mr + 7] = perc.memoire_droite;
                creature.entrees[base_mr + 8] = creature.neuromodulateur.clamp(-1.0, 1.0);
            }
            if objets_phys_actif {
                let base_op = base_niche
                    + usize::from(niche_actif) * 3
                    + culture.entrees_supplementaires()
                    + memoire_sociale_cfg.entrees_supplementaires()
                    + outils_cfg.entrees_supplementaires()
                    + memoire_rapide_cfg.entrees_supplementaires();
                let op_lu = tous_canaux
                    || base_op + 8 > 128
                    || (masque_conn & (((1u128 << 8) - 1) << base_op)) != 0;
                if op_lu {
                    let vals = objets_phys_soa.percevoir(
                        objets_phys_ref,
                        creature.corps.position,
                        ori_corps,
                        creature.objet_physique_porte,
                        objets_phys_cfg,
                    );
                    creature.entrees[base_op..base_op + 8].copy_from_slice(&vals);
                } else {
                    creature.entrees[base_op..base_op + 8].fill(0.0);
                }
                creature.abri_objet_phys = if a_objet_ancre_liaison {
                    abri_thermique_objets(objets_phys_ref, creature.corps.position, objets_phys_cfg)
                } else {
                    0.0
                };
            }

            // --- Phase 3 : décision cérébrale (entrees encore chaud en cache L1) ---
            let hebb_actif = cognition.actif && cognition.plasticite_hebb_active;
            let meta_actif = cognition.actif && cognition.meta_plasticite_active;
            match &mut creature.pilote {
                Pilote::Cerveau(cerveau) => {
                    if cerveau.est_recurrent() {
                        let gain = cognition.gain_emotionnel(
                            creature.peur,
                            creature.faim,
                            creature.fatigue,
                        );
                        cerveau.evaluer_ctrnn_module_avec(
                            &creature.entrees,
                            &mut creature.commandes,
                            &mut creature.etats_caches,
                            &creature.alphas_caches,
                            gain,
                            tampon,
                        );
                    } else {
                        cerveau.evaluer_avec(&creature.entrees, &mut creature.commandes, tampon);
                    }
                    if hebb_actif && creature.genome.plasticite_hebb > 0.01 {
                        cerveau.appliquer_hebb_neuromodule(
                            tampon,
                            creature.neuromodulateur,
                            cognition.taux_hebb_max * dt_pas * creature.genome.plasticite_hebb,
                            cognition.rappel_homeostatique * dt_pas,
                        );
                    }
                    if meta_actif && cerveau.nombre_synapses_plastiques() > 0 {
                        cerveau.appliquer_meta_plasticite(
                            tampon,
                            &creature.etats_caches,
                            creature.neuromodulateur,
                            cognition.poids_neuromod_interne,
                            cognition.taux_meta_max,
                            cognition.rappel_meta,
                            dt_pas,
                            cognition.poids_meta_max,
                            cognition.tau_eligibilite_min,
                            cognition.tau_eligibilite_max,
                        );
                    }
                }
                Pilote::Hasard => {
                    for commande in creature.commandes.iter_mut() {
                        *commande = creature.generateur.random::<f32>();
                    }
                }
            }
            if (hebb_actif || meta_actif || memoire_rapide_actif) && creature.neuromodulateur != 0.0
            {
                creature.neuromodulateur *= (-dt_pas / 1.5).exp();
                if creature.neuromodulateur.abs() < 1e-4 {
                    creature.neuromodulateur = 0.0;
                }
            }
            if social_actif {
                creature.cri = creature.commandes.get(2).copied().unwrap_or(0.0);
            }
            if niche_actif {
                creature.action_niche = creature
                    .commandes
                    .get(idx_sortie_niche)
                    .copied()
                    .unwrap_or(0.0);
            }
            if culture_actif {
                creature.signal_a = creature
                    .commandes
                    .get(idx_sortie_signal_a)
                    .copied()
                    .unwrap_or(0.0);
                creature.signal_b = creature
                    .commandes
                    .get(idx_sortie_signal_a + 1)
                    .copied()
                    .unwrap_or(0.0);
                if spectre_vocal_actif {
                    for k in 0..NB_BANDES_VOCALES {
                        creature.bandes_vocales[k] = creature
                            .commandes
                            .get(idx_sortie_signal_a + 2 + k)
                            .copied()
                            .unwrap_or(0.0);
                    }
                }
            }
            if outils_actif {
                creature.action_outil = creature
                    .commandes
                    .get(idx_sortie_outil)
                    .copied()
                    .unwrap_or(0.0);
            }
            if memoire_rapide_actif {
                let porte = creature
                    .commandes
                    .get(idx_sortie_mem_rap)
                    .copied()
                    .unwrap_or(0.0);
                let v0 = (creature
                    .commandes
                    .get(idx_sortie_mem_rap + 1)
                    .copied()
                    .unwrap_or(0.5)
                    - 0.5)
                    * 2.0;
                let v1 = (creature
                    .commandes
                    .get(idx_sortie_mem_rap + 2)
                    .copied()
                    .unwrap_or(0.5)
                    - 0.5)
                    * 2.0;
                creature.action_memoire_porte = porte;
                creature.action_memoire_val = [v0, v1];
                let cap_eff = memoire_rapide_cfg
                    .emplacements_effectifs(creature.genome.capacite_memoire_rapide);
                if let Some(mr) = creature.memoire_rapide.as_deref_mut() {
                    mr.decliner(dt_pas, memoire_rapide_cfg.declin_par_s);
                    if memoire_rapide_cfg.ecriture_par_neuromodulateur {
                        let m = creature.neuromodulateur.clamp(-1.0, 1.0);
                        if m.abs() > crate::memoire_rapide::SEUIL_SAILLANCE_ECRITURE {
                            mr.ecrire_modulee(
                                creature.derniere_signature_vue,
                                [m, v1],
                                1.0,
                                memoire_rapide_cfg.vitesse_ecriture,
                                dt_pas,
                                cap_eff,
                                true,
                            );
                        }
                    } else {
                        mr.ecrire_modulee(
                            creature.derniere_signature_vue,
                            [v0, v1],
                            porte,
                            memoire_rapide_cfg.vitesse_ecriture,
                            dt_pas,
                            cap_eff,
                            memoire_rapide_cfg.ecriture_modulee_par_saillance,
                        );
                    }
                }
            }
            if objets_phys_actif {
                creature.action_prehension = creature
                    .commandes
                    .get(idx_sortie_obj_phys)
                    .copied()
                    .unwrap_or(0.0);
                creature.action_impulsion = creature
                    .commandes
                    .get(idx_sortie_obj_phys + 1)
                    .copied()
                    .unwrap_or(0.0);
                creature.action_liaison = creature
                    .commandes
                    .get(idx_sortie_obj_phys + 2)
                    .copied()
                    .unwrap_or(0.0);
            }
        };

        #[cfg(feature = "parallel")]
        {
            if self.creatures.len() >= 128 {
                use rayon::prelude::*;
                self.creatures
                    .par_iter_mut()
                    .with_min_len(64)
                    .for_each_init(Vec::new, percevoir_et_decider_une);
                self.tampon_apercus = apercus;
                return;
            }
        }
        let mut tampon = std::mem::take(&mut self.tampon_neurones);
        for creature in &mut self.creatures {
            percevoir_et_decider_une(&mut tampon, creature);
        }
        self.tampon_neurones = tampon;
        self.tampon_apercus = apercus;
    }

    /// 2. Perception : remplit toutes les entrées des yeux (utilisée par les
    ///    tests unitaires).
    #[allow(dead_code)]
    pub(super) fn percevoir(&mut self) {
        self.percevoir_interne(true);
    }

    /// 2. Perception interne (conservée pour les tests unitaires ciblés).
    #[allow(dead_code)]
    pub(super) fn percevoir_interne(&mut self, tous_canaux: bool) {
        let nombre_canaux = self.config.nombre_canaux();
        let social_actif = self.config.social.actif;
        if self.granules_vue_sale {
            self.grille_granules_vue.reconstruire(
                self.granules
                    .iter()
                    .filter(|g| !g.retiree)
                    .map(|g| (g.position, g.espece)),
            );
            self.granules_vue_sale = false;
        }
        let mut apercus = std::mem::take(&mut self.tampon_apercus);
        apercus.clear();
        if (self.config.predation.actif
            || self.config.memoire_sociale.actif
            || self.config.memoire_rapide.actif)
            && !self.grille_corps_a_jour
        {
            self.reconstruire_grille_corps();
        }
        let mut rayon_max_arme = 0.0f32;
        if self.config.predation.actif {
            let cognition_actif = self.config.cognition.actif;
            let cognition = &self.config.cognition;
            let niche_actif_vis = self.config.niche.actif;
            let dissim_nid = self.config.niche.dissimulation_nid;
            apercus.extend(self.creatures.iter().map(|c| {
                let arme = c.genome.machoire.is_some();
                if arme && c.corps.rayon > rayon_max_arme {
                    rayon_max_arme = c.corps.rayon;
                }
                let mut vis = if cognition_actif && c.genome.camouflage > 0.0 {
                    cognition.facteur_visibilite(c.genome.camouflage, c.corps.vitesse.norme())
                } else {
                    1.0
                };
                if niche_actif_vis && c.abri_nid > 0.0 {
                    vis *= (1.0 - dissim_nid * c.abri_nid).clamp(0.05, 1.0);
                }
                Apercu {
                    id: c.id,
                    rayon: c.corps.rayon,
                    arme,
                    lignee: c.fondateur,
                    classe: c.genome.classe(),
                    cri: c.cri,
                    facteur_visibilite: vis,
                }
            }));
            self.grille_armes.reconstruire(
                0.0,
                self.creatures
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.genome.machoire.is_some())
                    .map(|(rang, c)| {
                        (
                            c.corps.position,
                            EntreeCorps {
                                id: c.id,
                                position: c.corps.position,
                                rayon: c.corps.rayon,
                                rang: rang as u32,
                            },
                        )
                    }),
            );
            if social_actif && self.config.social.portee_cri > 0.0 {
                self.grille_crieurs.reconstruire(
                    0.0,
                    self.creatures
                        .iter()
                        .filter(|c| c.cri > crate::social::SEUIL_CRI_ACOUSTIQUE)
                        .map(|c| {
                            (
                                c.corps.position,
                                Crieur {
                                    id: c.id,
                                    position: c.corps.position,
                                    cri: c.cri,
                                    classe: c.genome.classe(),
                                },
                            )
                        }),
                );
            }
        }
        let predation = &self.config.predation;
        let social = &self.config.social;
        let portee_cri = social.portee_cri;
        let vie_interieure_actif = self.config.vie_interieure.actif;
        let facteur_peur = if vie_interieure_actif {
            (-self.config.pas_de_temps / self.config.vie_interieure.duree_peur).exp()
        } else {
            0.0
        };
        let inv_energie_max = 1.0 / (self.energie_max_creature.milliemes().max(1) as f32);
        let jour_actif = self.config.climat.duree_jour > 0.0;
        let lumiere = if jour_actif {
            self.config.climat.lumiere(self.temps_simule())
        } else {
            1.0
        };
        let climat = &self.config.climat;
        let flore_actif = self.config.flore.actif;
        let poids_olfaction = if self.config.ecologie.actif && self.config.ecologie.olfaction_active
        {
            self.config.ecologie.poids_olfaction
        } else {
            0.0
        };
        let odeurs = self.odeurs.as_ref();
        let vol = &self.config.vol;
        let grille_granules = &self.grille_granules_vue;
        let grille_corps = &self.grille_corps;
        let apercus_ref = apercus.as_slice();
        let grille_crieurs = &self.grille_crieurs;
        let traiter_creature = |creature: &mut Creature| {
            if vie_interieure_actif {
                creature.faim =
                    (1.0 - creature.energie.milliemes() as f32 * inv_energie_max).clamp(0.0, 1.0);
                creature.peur *= facteur_peur;
            }
            let masque: u128 = if tous_canaux {
                u128::MAX
            } else {
                match &creature.pilote {
                    Pilote::Cerveau(cerveau) => cerveau.masque_entrees_lues(),
                    Pilote::Hasard => 0,
                }
            };
            let besoin_danger_peur = vie_interieure_actif && nombre_canaux >= 3;
            if masque == 0 && !besoin_danger_peur {
                if vie_interieure_actif {
                    let base = creature.yeux_precalcules.len() * nombre_canaux;
                    creature.entrees[base] = creature.faim;
                    creature.entrees[base + 1] = creature.peur;
                    creature.entrees[base + 2] = creature.fatigue;
                }
                return;
            }
            let (moi, mon_rayon, ma_lignee, ma_classe) = (
                creature.id,
                creature.corps.rayon,
                creature.fondateur,
                creature.genome.classe(),
            );
            let pos_corps = creature.corps.position;
            let ori_corps = creature.corps.orientation;
            let (sin_corps, cos_corps) = ori_corps.sin_cos();
            let mut facteur_portee = if jour_actif {
                climat.facteur_vue(lumiere, creature.genome.vision_nocturne)
            } else {
                1.0
            };
            if vol.actif && creature.hauteur_vol > 0.1 {
                facteur_portee *= vol.facteur_vue(creature.hauteur_vol);
            }
            let valences = if flore_actif {
                creature.memoire_delta.valences()
            } else {
                [0.0; 4]
            };
            let a_aversion = flore_actif && valences.iter().any(|&v| v < -0.05);
            let est_lu = |idx: usize| idx >= 128 || (masque & (1u128 << idx)) != 0;

            for (numero_oeil, pre) in creature.yeux_precalcules.iter().enumerate() {
                let idx_nour = numero_entree(numero_oeil, 0, nombre_canaux);
                let lire_nour = est_lu(idx_nour);
                let (lire_proie, lire_danger, lire_allie) = if nombre_canaux >= 3 {
                    (
                        est_lu(numero_entree(numero_oeil, 1, nombre_canaux)),
                        est_lu(numero_entree(numero_oeil, 2, nombre_canaux)) || besoin_danger_peur,
                        nombre_canaux >= 4 && est_lu(numero_entree(numero_oeil, 3, nombre_canaux)),
                    )
                } else {
                    (false, false, false)
                };
                if !lire_nour && !lire_proie && !lire_danger && !lire_allie {
                    continue;
                }

                let oeil_rapide = OeilRapide::depuis_precalcule_echelle(
                    pre,
                    pos_corps,
                    ori_corps,
                    sin_corps,
                    cos_corps,
                    facteur_portee,
                );

                let inverser_y = oeil_rapide.direction_unitaire().y < 0.0;
                let mut intensite_toxine = 0.0f32;
                if !flore_actif {
                    if lire_nour {
                        let mut intensite_nourriture = 0.0f32;
                        grille_granules.parcourir_tranches_boite(
                            oeil_rapide.min,
                            oeil_rapide.max,
                            inverser_y,
                            |xs, ys, _| {
                                intensite_nourriture = oeil_rapide.meilleure_visibilite_tranche(
                                    xs,
                                    ys,
                                    intensite_nourriture,
                                );
                            },
                        );
                        creature.entrees[idx_nour] = intensite_nourriture;
                    }
                } else if lire_nour || (lire_danger && a_aversion) {
                    let mut intensite_nourriture = 0.0f32;
                    grille_granules.parcourir_tranches_boite(
                        oeil_rapide.min,
                        oeil_rapide.max,
                        inverser_y,
                        |xs, ys, esps| {
                            oeil_rapide.meilleure_visibilite_flore_tranche(
                                xs,
                                ys,
                                esps,
                                &valences,
                                lire_nour,
                                lire_danger,
                                &mut intensite_nourriture,
                                &mut intensite_toxine,
                            );
                        },
                    );
                    if lire_nour {
                        creature.entrees[idx_nour] = intensite_nourriture;
                    }
                }

                if lire_proie || lire_danger || lire_allie {
                    let mut intensite_proie = 0.0f32;
                    let mut intensite_danger = 0.0f32;
                    let mut intensite_allie = 0.0f32;
                    grille_corps.parcourir_boite(oeil_rapide.min, oeil_rapide.max, |entree| {
                        let rang = entree.rang;
                        if rang == u32::MAX {
                            return; // une bille
                        }
                        let a = &apercus_ref[rang as usize];
                        if a.id == moi {
                            return;
                        }
                        let est_proie = lire_proie
                            && predation.peut_mordre(
                                mon_rayon, ma_lignee, ma_classe, a.rayon, a.lignee, a.classe,
                            );
                        let est_danger = lire_danger
                            && a.arme
                            && predation.peut_mordre(
                                a.rayon, a.lignee, a.classe, mon_rayon, ma_lignee, ma_classe,
                            );
                        let est_allie = lire_allie && a.classe == ma_classe;
                        let f_vis = a.facteur_visibilite;
                        if f_vis == 1.0 {
                            if est_proie && est_danger {
                                let seuil = intensite_proie.min(intensite_danger);
                                let vis = oeil_rapide.visibilite_si_mieux(entree.position, seuil);
                                if vis > seuil {
                                    intensite_proie = intensite_proie.max(vis);
                                    intensite_danger = intensite_danger.max(vis);
                                }
                            } else if est_proie {
                                intensite_proie = oeil_rapide
                                    .visibilite_si_mieux(entree.position, intensite_proie);
                            } else if est_danger {
                                intensite_danger = oeil_rapide
                                    .visibilite_si_mieux(entree.position, intensite_danger);
                            }
                        } else if (est_proie || est_danger) && f_vis > 0.0 {
                            let seuil_eff = if est_proie && est_danger {
                                intensite_proie.min(intensite_danger)
                            } else if est_proie {
                                intensite_proie
                            } else {
                                intensite_danger
                            };
                            let vis_brut = oeil_rapide
                                .visibilite_si_au_dessus(entree.position, seuil_eff / f_vis);
                            if vis_brut > 0.0 {
                                let vis = vis_brut * f_vis;
                                if est_proie && vis > intensite_proie {
                                    intensite_proie = vis;
                                }
                                if est_danger && vis > intensite_danger {
                                    intensite_danger = vis;
                                }
                            }
                        }
                        if est_allie {
                            let mult = social.intensite_signal_visuel(a.cri);
                            if mult > 0.0 {
                                let vis = oeil_rapide
                                    .visibilite_si_mieux(entree.position, intensite_allie / mult);
                                let eff = vis * mult;
                                if eff > intensite_allie {
                                    intensite_allie = eff;
                                }
                            }
                        }
                    });
                    if lire_allie && portee_cri > 0.0 && !grille_crieurs.est_vide() {
                        let facteur_cri = portee_cri / pre.portee.max(1e-4);
                        let oeil_cri_rapide = OeilRapide::depuis_precalcule_echelle(
                            pre,
                            pos_corps,
                            ori_corps,
                            sin_corps,
                            cos_corps,
                            facteur_cri,
                        );
                        grille_crieurs.parcourir_boite(
                            oeil_cri_rapide.min,
                            oeil_cri_rapide.max,
                            |c| {
                                if c.id == moi || c.classe != ma_classe || c.cri <= intensite_allie
                                {
                                    return;
                                }
                                let vis = oeil_cri_rapide
                                    .visibilite_si_au_dessus(c.position, intensite_allie / c.cri);
                                if vis > 0.0 {
                                    let eff = vis * c.cri;
                                    if eff > intensite_allie {
                                        intensite_allie = eff;
                                    }
                                }
                            },
                        );
                    }
                    if lire_proie {
                        let mut val_proie = intensite_proie;
                        if val_proie == 0.0
                            && let Some(od) = odeurs
                            && poids_olfaction > 0.0
                            && ma_classe != Classe::Herbivore
                        {
                            let pt = oeil_rapide.oeil.position
                                + oeil_rapide.direction_unitaire()
                                    * (oeil_rapide.oeil.portee * 0.75);
                            val_proie = od.sentir_proie_bilineaire(pt) * poids_olfaction;
                        }
                        creature.entrees[numero_entree(numero_oeil, 1, nombre_canaux)] = val_proie;
                    }
                    if lire_danger {
                        let mut val_danger = intensite_danger.max(intensite_toxine);
                        if val_danger == 0.0
                            && let Some(od) = odeurs
                            && poids_olfaction > 0.0
                            && ma_classe == Classe::Herbivore
                        {
                            let pt = oeil_rapide.oeil.position
                                + oeil_rapide.direction_unitaire()
                                    * (oeil_rapide.oeil.portee * 0.75);
                            val_danger = od.sentir_danger_bilineaire(pt) * poids_olfaction;
                        }
                        creature.entrees[numero_entree(numero_oeil, 2, nombre_canaux)] = val_danger;
                        if vie_interieure_actif && intensite_danger > creature.peur {
                            creature.peur = intensite_danger;
                        }
                    }
                    if lire_allie {
                        creature.entrees[numero_entree(numero_oeil, 3, nombre_canaux)] =
                            intensite_allie;
                    }
                }
            }

            if vie_interieure_actif {
                let base = creature.yeux_precalcules.len() * nombre_canaux;
                creature.entrees[base] = creature.faim;
                creature.entrees[base + 1] = creature.peur;
                creature.entrees[base + 2] = creature.fatigue;
            }
        };
        #[cfg(feature = "parallel")]
        {
            if self.creatures.len() >= 128 {
                use rayon::prelude::*;
                self.creatures
                    .par_iter_mut()
                    .with_min_len(64)
                    .for_each(traiter_creature);
            } else {
                self.creatures.iter_mut().for_each(traiter_creature);
            }
        }
        #[cfg(not(feature = "parallel"))]
        {
            self.creatures.iter_mut().for_each(traiter_creature);
        }
        self.tampon_apercus = apercus;
    }

    /// 3. Évaluation des cerveaux (conservée pour les tests unitaires ciblés).
    #[allow(dead_code)]
    pub(super) fn decider(&mut self) {
        let social_actif = self.config.social.actif;
        let niche_actif = self.config.niche.actif;
        let culture_actif = self.config.culture.actif;
        let spectre_vocal_actif = culture_actif && self.config.culture.spectre_vocal_actif;
        let outils_actif = self.config.outils.actif;
        let memoire_rapide_cfg = &self.config.memoire_rapide;
        let memoire_rapide_actif = memoire_rapide_cfg.actif;
        let objets_phys_actif = self.config.objets_physiques.actif;
        let idx_sortie_niche = 2 + usize::from(social_actif);
        let idx_sortie_signal_a = idx_sortie_niche + usize::from(niche_actif);
        let idx_sortie_outil = idx_sortie_signal_a + self.config.culture.sorties_supplementaires();
        let idx_sortie_mem_rap = idx_sortie_outil + usize::from(outils_actif);
        let idx_sortie_obj_phys = idx_sortie_mem_rap + if memoire_rapide_actif { 3 } else { 0 };
        let cognition = &self.config.cognition;
        let dt_pas = self.config.pas_de_temps;
        let hebb_actif = cognition.actif && cognition.plasticite_hebb_active;
        let meta_actif = cognition.actif && cognition.meta_plasticite_active;
        let taux_hebb_pas = cognition.taux_hebb_max * dt_pas;
        let rappel_hebb_pas = cognition.rappel_homeostatique * dt_pas;
        let declin_neuromod = (-dt_pas / 1.5).exp();
        let evaluer_une = |tampon: &mut Vec<f32>, creature: &mut Creature| {
            match &mut creature.pilote {
                Pilote::Cerveau(cerveau) => {
                    if cerveau.est_recurrent() {
                        let gain = cognition.gain_emotionnel(
                            creature.peur,
                            creature.faim,
                            creature.fatigue,
                        );
                        cerveau.evaluer_ctrnn_module_avec(
                            &creature.entrees,
                            &mut creature.commandes,
                            &mut creature.etats_caches,
                            &creature.alphas_caches,
                            gain,
                            tampon,
                        );
                    } else {
                        cerveau.evaluer_avec(&creature.entrees, &mut creature.commandes, tampon);
                    }
                    if hebb_actif && creature.genome.plasticite_hebb > 0.01 {
                        cerveau.appliquer_hebb_neuromodule(
                            tampon,
                            creature.neuromodulateur,
                            taux_hebb_pas * creature.genome.plasticite_hebb,
                            rappel_hebb_pas,
                        );
                    }
                    if meta_actif && cerveau.nombre_synapses_plastiques() > 0 {
                        cerveau.appliquer_meta_plasticite(
                            tampon,
                            &creature.etats_caches,
                            creature.neuromodulateur,
                            cognition.poids_neuromod_interne,
                            cognition.taux_meta_max,
                            cognition.rappel_meta,
                            dt_pas,
                            cognition.poids_meta_max,
                            cognition.tau_eligibilite_min,
                            cognition.tau_eligibilite_max,
                        );
                    }
                }
                Pilote::Hasard => {
                    for commande in creature.commandes.iter_mut() {
                        *commande = creature.generateur.random::<f32>();
                    }
                }
            }
            if (hebb_actif || meta_actif || memoire_rapide_actif) && creature.neuromodulateur != 0.0
            {
                creature.neuromodulateur *= declin_neuromod;
                if creature.neuromodulateur.abs() < 1e-4 {
                    creature.neuromodulateur = 0.0;
                }
            }
            if social_actif {
                creature.cri = creature.commandes.get(2).copied().unwrap_or(0.0);
            }
            if niche_actif {
                creature.action_niche = creature
                    .commandes
                    .get(idx_sortie_niche)
                    .copied()
                    .unwrap_or(0.0);
            }
            if culture_actif {
                creature.signal_a = creature
                    .commandes
                    .get(idx_sortie_signal_a)
                    .copied()
                    .unwrap_or(0.0);
                creature.signal_b = creature
                    .commandes
                    .get(idx_sortie_signal_a + 1)
                    .copied()
                    .unwrap_or(0.0);
                if spectre_vocal_actif {
                    for k in 0..NB_BANDES_VOCALES {
                        creature.bandes_vocales[k] = creature
                            .commandes
                            .get(idx_sortie_signal_a + 2 + k)
                            .copied()
                            .unwrap_or(0.0);
                    }
                }
            }
            if outils_actif {
                creature.action_outil = creature
                    .commandes
                    .get(idx_sortie_outil)
                    .copied()
                    .unwrap_or(0.0);
            }
            if memoire_rapide_actif {
                let porte = creature
                    .commandes
                    .get(idx_sortie_mem_rap)
                    .copied()
                    .unwrap_or(0.0);
                let v0 = (creature
                    .commandes
                    .get(idx_sortie_mem_rap + 1)
                    .copied()
                    .unwrap_or(0.5)
                    - 0.5)
                    * 2.0;
                let v1 = (creature
                    .commandes
                    .get(idx_sortie_mem_rap + 2)
                    .copied()
                    .unwrap_or(0.5)
                    - 0.5)
                    * 2.0;
                creature.action_memoire_porte = porte;
                creature.action_memoire_val = [v0, v1];
            }
            if objets_phys_actif {
                creature.action_prehension = creature
                    .commandes
                    .get(idx_sortie_obj_phys)
                    .copied()
                    .unwrap_or(0.0);
                creature.action_impulsion = creature
                    .commandes
                    .get(idx_sortie_obj_phys + 1)
                    .copied()
                    .unwrap_or(0.0);
                creature.action_liaison = creature
                    .commandes
                    .get(idx_sortie_obj_phys + 2)
                    .copied()
                    .unwrap_or(0.0);
            }
        };
        #[cfg(feature = "parallel")]
        {
            if self.creatures.len() >= 128 {
                use rayon::prelude::*;
                self.creatures
                    .par_iter_mut()
                    .with_min_len(64)
                    .for_each_init(Vec::new, evaluer_une);
                return;
            }
        }
        let tampon = &mut self.tampon_neurones;
        for creature in &mut self.creatures {
            evaluer_une(tampon, creature);
        }
    }
}

/// Inversion exacte de la fonction de répartition d'une densité linéaire
/// `1 + w × (1 − 2t)` sur `[0 ; 1]`, pour `w ∈ [−1 ; 1]`.
pub(super) fn inverser_gradient_signe(w: f32, u: f32) -> f32 {
    if w >= 0.0 {
        let un_plus_w = 1.0 + w;
        let disc = (un_plus_w * un_plus_w - 4.0 * w * u).max(0.0);
        (2.0 * u / (un_plus_w + disc.sqrt())).clamp(0.0, 1.0)
    } else {
        1.0 - inverser_gradient_signe(-w, 1.0 - u)
    }
}

/// Ce qu'un œil sait d'une autre créature (prédation) : copie prise au
/// début de la perception, indexée comme `creatures`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Apercu {
    id: Identifiant,
    rayon: f32,
    /// Munie d'une mâchoire.
    arme: bool,
    /// Fondateur de sa lignée (reconnaître les siens).
    lignee: Identifiant,
    /// Classe du génome (herbivore, omnivore, carnivore).
    classe: Classe,
    /// Intensité du cri courant (`[0 ; 1]`, étape 8b.3b).
    cri: f32,
    /// Facteur de visibilité résiduelle lié au camouflage (`[0,05 ; 1]`, étape 10b).
    facteur_visibilite: f32,
}

/// Créature émettant un cri acoustique audible à distance (étape 8b.3b).
#[derive(Debug, Clone, Copy)]
pub(super) struct Crieur {
    id: Identifiant,
    position: Vec2,
    cri: f32,
    classe: Classe,
}
