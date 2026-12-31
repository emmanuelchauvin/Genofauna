//! Calcul déterministe de l'empreinte 64 bits d'un `Monde`.

use super::*;

impl Monde {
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
        let c = &self.cumuls;
        for valeur in [
            c.nees,
            c.morts,
            c.somme_ages_morts,
            c.granules_mangees,
            c.granules_de_carcasse,
        ] {
            e.ecrire_u64(valeur);
        }

        e.ecrire_u64(self.granules.len() as u64);
        for granule in &self.granules {
            e.ecrire_u64(granule.id);
            e.ecrire_f32(granule.position.x);
            e.ecrire_f32(granule.position.y);
            e.ecrire_i64(granule.energie.milliemes());
        }

        e.ecrire_u64(self.creatures.len() as u64);
        for creature in &self.creatures {
            e.ecrire_u64(creature.id);
            ecrire_corps(&mut e, &creature.corps);
            e.ecrire_i64(creature.energie.milliemes());
            e.ecrire_i64(creature.energie_corps.milliemes());
            e.ecrire_u64(creature.age);
            e.ecrire_u64(creature.granules_mangees);
            e.ecrire_i64(creature.energie_mangee.milliemes());
            for &commande in &creature.commandes {
                e.ecrire_f32(commande);
            }
            e.ecrire_u128(creature.generateur.get_word_pos());
        }

        e.ecrire_u64(self.billes.len() as u64);
        for bille in &self.billes {
            e.ecrire_u64(bille.id);
            ecrire_corps(&mut e, &bille.corps);
            e.ecrire_u128(bille.generateur.get_word_pos());
        }

        // Évolution : seulement si elle est active, pour que les mondes des
        // étapes précédentes gardent leurs empreintes.
        if self.config.evolution.actif {
            e.ecrire_u64(self.cumuls.naissances);
            e.ecrire_u64(self.cumuls.reensemencements);
            for creature in &self.creatures {
                e.ecrire_u64(creature.parent.unwrap_or(0));
                e.ecrire_u64(u64::from(creature.generation));
                e.ecrire_u64(creature.fondateur);
                e.ecrire_u64(u64::from(creature.descendants));
                ecrire_genome(&mut e, &creature.genome);
            }
            e.ecrire_u64(self.archive.len() as u64);
            for entree in &self.archive {
                e.ecrire_u64(entree.id);
                e.ecrire_u64(u64::from(entree.descendants));
            }
        }
        // Prédation : seulement si elle est active (étape 5b).
        if self.config.predation.actif {
            for creature in &self.creatures {
                let taille = creature.genome.machoire.map_or(-1.0, |m| m.taille);
                e.ecrire_f32(taille);
                e.ecrire_f32(creature.genome.regime);
                e.ecrire_u64(u64::from(creature.proies_tuees));
            }
            e.ecrire_u64(self.cumuls.morsures);
            e.ecrire_u64(self.cumuls.morts_tuees);
            e.ecrire_i64(self.cumuls.energie_predation.milliemes());
        }
        // Vie intérieure : seulement si elle est active (étape 7a).
        if self.config.vie_interieure.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.faim);
                e.ecrire_f32(creature.peur);
                e.ecrire_f32(creature.fatigue);
            }
        }
        // Mémoire récurrente CTRNN : seulement si elle est active (étape 7b).
        if self.config.vie_interieure.memoire_recurrente {
            for creature in &self.creatures {
                for n in &creature.genome.neurones_caches {
                    e.ecrire_f32(n.tau);
                }
                e.ecrire_u64(creature.etats_caches.len() as u64);
                for &h in &creature.etats_caches {
                    e.ecrire_f32(h);
                }
            }
        }
        // Flore diversifiée & DeltaNet : seulement si actif (étape 8b.3a).
        if self.config.flore.actif {
            for granule in &self.granules {
                e.ecrire_u64(u64::from(granule.espece));
            }
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.plasticite_delta);
                for v in creature.memoire_delta.valences() {
                    e.ecrire_f32(v);
                }
            }
        }
        // Carapace & vie sociale : seulement si actif (étape 8b.3b).
        if self.config.social.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.carapace);
                e.ecrire_f32(creature.genome.biais_cri);
                e.ecrire_f32(creature.cri);
            }
        }
        // Vie aquatique & amphibie : seulement si actif (étape 8b.3c).
        if self.config.terrain.actif && self.config.terrain.vie_aquatique {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.aquatique);
            }
        }
        // Faune aérienne / vol 3D : seulement si actif (étape 9a).
        if self.config.vol.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.vol);
                e.ecrire_f32(creature.hauteur_vol);
            }
        }
        // Reproduction sexuée & spéciation : seulement si actif (étape 10a).
        if self.config.reproduction.actif {
            e.ecrire_u64(self.registre_especes.nombre_actives() as u64);
            for creature in &self.creatures {
                e.ecrire_u64(u64::from(creature.espece_id));
            }
        }
        // Cognition avancée 10b : seulement si actif.
        if self.config.cognition.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.camouflage);
            }
        }
        // Écologie avancée 10c : seulement si actif.
        if self.config.ecologie.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.venin);
                e.ecrire_f32(creature.empoisonnement);
            }
        }
        // Construction de niche physique : seulement si actif (étape 12).
        if self.config.niche.actif {
            e.ecrire_u64(self.nids.len() as u64);
            for nid in &self.nids {
                e.ecrire_u64(nid.id);
                e.ecrire_f32(nid.position.x);
                e.ecrire_f32(nid.position.y);
                e.ecrire_i64(nid.energie_structure.milliemes());
                e.ecrire_u64(u64::from(nid.espece_id));
                e.ecrire_u64(nid.fondateur);
                e.ecrire_u64(u64::from(nid.depots_caches));
            }
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.biais_niche);
                e.ecrire_i64(creature.energie_transportee.milliemes());
                e.ecrire_f32(creature.action_niche);
                e.ecrire_u64(u64::from(creature.cooldown_niche));
            }
        }
        // Communication multi-canaux & culture : seulement si actif (étape 13).
        if self.config.culture.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.biais_signal_a);
                e.ecrire_f32(creature.genome.biais_signal_b);
                e.ecrire_f32(creature.signal_a);
                e.ecrire_f32(creature.signal_b);
                e.ecrire_f32(creature.ecoute_a);
                e.ecrire_f32(creature.ecoute_b);
            }
        }
        // Mémoire sociale individuelle : seulement si actif (étape 17b — Palier 2).
        if self.config.memoire_sociale.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.memoire_sociale);
                for ent in creature.memoire_sociale.entrees() {
                    e.ecrire_u64(ent.id_autre);
                    e.ecrire_f32(ent.reputation);
                    e.ecrire_f32(ent.familiarite);
                }
            }
        }
        // Objets manipulables & coques dures : seulement si actif (étape 17c — Palier 3).
        if self.config.outils.actif {
            e.ecrire_u64(self.objets.len() as u64);
            for obj in &self.objets {
                e.ecrire_u64(obj.id);
                e.ecrire_f32(obj.position.x);
                e.ecrire_f32(obj.position.y);
                e.ecrire_u64(obj.porteur.unwrap_or(0));
            }
            e.ecrire_u64(self.coques.len() as u64);
            for coq in &self.coques {
                e.ecrire_u64(coq.id);
                e.ecrire_f32(coq.position.x);
                e.ecrire_f32(coq.position.y);
                e.ecrire_i64(coq.energie.milliemes());
            }
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.biais_outil);
                e.ecrire_u64(creature.objet_porte.unwrap_or(0));
                e.ecrire_f32(creature.action_outil);
                e.ecrire_u64(u64::from(creature.cooldown_outil));
            }
        }
        // Méta-plasticité locale V2.1 : seulement si actif (étape 18a).
        if self.config.cognition.actif && self.config.cognition.meta_plasticite_active {
            for creature in &self.creatures {
                e.ecrire_f32(creature.neuromodulateur);
                e.ecrire_u64(creature.genome.regles_plasticite.len() as u64);
                for r in &creature.genome.regles_plasticite {
                    e.ecrire_f32(r.plasticite.eta);
                    e.ecrire_f32(r.plasticite.a);
                    e.ecrire_f32(r.plasticite.b);
                    e.ecrire_f32(r.plasticite.c);
                    e.ecrire_f32(r.plasticite.d);
                    e.ecrire_f32(r.plasticite.tau_eligibilite);
                }
                e.ecrire_u64(creature.genome.modulateurs_internes.len() as u64);
                for &id_mod in &creature.genome.modulateurs_internes {
                    e.ecrire_u64(u64::from(id_mod));
                }
                if let Pilote::Cerveau(cerveau) = &creature.pilote {
                    for &(_, poids) in cerveau.liens_actifs() {
                        e.ecrire_f32(poids);
                    }
                    for &trace in cerveau.traces_eligibilite() {
                        e.ecrire_f32(trace);
                    }
                }
            }
        }
        // Mémoire rapide V2.2 : seulement si actif (étape 18b).
        if self.config.memoire_rapide.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.capacite_memoire_rapide);
                e.ecrire_f32(creature.genome.biais_memoire_porte);
                e.ecrire_f32(creature.genome.biais_memoire_val0);
                e.ecrire_f32(creature.genome.biais_memoire_val1);
                e.ecrire_f32(creature.neuromodulateur);
                for &s in &creature.signature_individuelle {
                    e.ecrire_f32(s);
                }
                if let Some(mr) = creature.memoire_rapide.as_deref() {
                    for slot in mr.emplacements() {
                        e.ecrire_f32(slot.force);
                        for &c in &slot.cle {
                            e.ecrire_f32(c);
                        }
                        for &v in &slot.valeur {
                            e.ecrire_f32(v);
                        }
                    }
                }
            }
        }
        // Physique combinatoire unifiée V2.3 : seulement si actif (étape 18c).
        if self.config.objets_physiques.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.biais_prehension);
                e.ecrire_f32(creature.genome.biais_impulsion);
                e.ecrire_f32(creature.genome.biais_liaison);
                e.ecrire_u64(creature.objet_physique_porte.unwrap_or(0));
            }
            e.ecrire_u64(self.objets_physiques.len() as u64);
            for obj in &self.objets_physiques {
                e.ecrire_u64(obj.id);
                e.ecrire_f32(obj.position.x);
                e.ecrire_f32(obj.position.y);
                e.ecrire_f32(obj.vitesse.x);
                e.ecrire_f32(obj.vitesse.y);
                e.ecrire_f32(obj.masse);
                e.ecrire_f32(obj.integrite);
                e.ecrire_i64(obj.energie_interne.milliemes());
                e.ecrire_i64(obj.energie_liaison.milliemes());
                e.ecrire_u64(obj.porteur.unwrap_or(0));
                e.ecrire_u64(obj.lie_a.unwrap_or(0));
            }
        }
        // Spectre vocal continu & modularité protégée V2.4 : seulement si actif (étape 18d).
        if (self.config.culture.actif
            && (self.config.culture.spectre_vocal_actif
                || self.config.culture.observation_comportementale))
            || (self.config.cognition.actif && self.config.cognition.modularite_protegee)
        {
            for creature in &self.creatures {
                for &b in &creature.bandes_vocales {
                    e.ecrire_f32(b);
                }
                for &bv in &creature.genome.biais_vocal {
                    e.ecrire_f32(bv);
                }
                for &t in &creature.genome.taux_mutation_modules {
                    e.ecrire_f32(t);
                }
            }
        }
        e.valeur()
    }

    // --- Étapes d'un pas ---------------------------------------------------
}

/// Ajoute à l'empreinte tous les gènes d'un génome.
pub(super) fn ecrire_genome(e: &mut Empreinte, g: &Genome) {
    e.ecrire_f32(g.rayon);
    e.ecrire_u64(g.paires_yeux.len() as u64);
    for p in &g.paires_yeux {
        e.ecrire_u64(u64::from(p.id));
        e.ecrire_f32(p.angle);
        e.ecrire_f32(p.demi_angle);
        e.ecrire_f32(p.portee);
    }
    e.ecrire_u64(u64::from(g.paire_deplaceurs.id));
    e.ecrire_f32(g.paire_deplaceurs.force);
    for biais in g.biais_sorties {
        e.ecrire_f32(biais);
    }
    e.ecrire_u64(g.neurones_caches.len() as u64);
    for n in &g.neurones_caches {
        e.ecrire_u64(u64::from(n.id));
        e.ecrire_f32(n.biais);
    }
    e.ecrire_u64(g.cables.len() as u64);
    for c in &g.cables {
        ecrire_ref_neurone(e, c.source);
        ecrire_ref_neurone(e, c.cible);
        e.ecrire_f32(c.poids);
        e.ecrire_u64(u64::from(c.actif));
    }
    e.ecrire_u64(u64::from(g.prochain_id));
}

/// Ajoute à l'empreinte une référence de neurone (sorte, puis champs).
pub(super) fn ecrire_ref_neurone(e: &mut Empreinte, r: RefNeurone) {
    let cote = |c: Cote| u64::from(c == Cote::Droite);
    match r {
        RefNeurone::Entree {
            paire,
            cote: c,
            canal,
        } => {
            for valeur in [0, u64::from(paire), cote(c), u64::from(canal)] {
                e.ecrire_u64(valeur);
            }
        }
        RefNeurone::Sortie { cote: c } => {
            e.ecrire_u64(1);
            e.ecrire_u64(cote(c));
        }
        RefNeurone::Cache { id } => {
            e.ecrire_u64(2);
            e.ecrire_u64(u64::from(id));
        }
        RefNeurone::Interne { etat } => {
            e.ecrire_u64(3);
            e.ecrire_u64(etat.rang() as u64);
        }
        RefNeurone::Cri => {
            e.ecrire_u64(4);
        }
        RefNeurone::Niche => {
            e.ecrire_u64(5);
        }
        RefNeurone::SignalA => {
            e.ecrire_u64(6);
        }
        RefNeurone::SignalB => {
            e.ecrire_u64(7);
        }
        RefNeurone::ActionOutil => {
            e.ecrire_u64(8);
        }
        RefNeurone::MemoirePorte => {
            e.ecrire_u64(9);
        }
        RefNeurone::MemoireValEcrire0 => {
            e.ecrire_u64(10);
        }
        RefNeurone::MemoireValEcrire1 => {
            e.ecrire_u64(11);
        }
        RefNeurone::Prehension => {
            e.ecrire_u64(12);
        }
        RefNeurone::Impulsion => {
            e.ecrire_u64(13);
        }
        RefNeurone::Liaison => {
            e.ecrire_u64(14);
        }
        RefNeurone::VocalBande0 => {
            e.ecrire_u64(15);
        }
        RefNeurone::VocalBande1 => {
            e.ecrire_u64(16);
        }
        RefNeurone::VocalBande2 => {
            e.ecrire_u64(17);
        }
    }
}

/// Ajoute à l'empreinte tous les champs d'un corps physique.
pub(super) fn ecrire_corps(e: &mut Empreinte, c: &CorpsPhysique) {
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
}
