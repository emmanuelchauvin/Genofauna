//! Export, import et migration inter-îlots / Grille distribuée.

use super::*;

impl Monde {
    /// Marque l'îlot d'origine de toutes les créatures vivantes (utilisé à
    /// l'initialisation d'un archipel).
    pub fn definir_ilot_origine_tous(&mut self, code: u16) {
        for creature in &mut self.creatures {
            creature.ilot_origine = code;
        }
    }

    /// Exporte une créature vivante par son identifiant dans le format autonome
    /// versionné (migrations et import/export manuel).
    pub fn exporter_creature(&self, id: Identifiant, nom_ilot: &str) -> Option<CreatureExportee> {
        let rang = self.creatures.binary_search_by_key(&id, |c| c.id).ok()?;
        let creature = &self.creatures[rang];
        if creature.morte {
            return None;
        }
        Some(CreatureExportee::depuis_creature(
            creature,
            nom_ilot.to_string(),
        ))
    }

    /// Extrait une créature vivante précise (capture / transfert manuel entre
    /// îlots, étape 8a). La créature quitte ce monde en emportant son énergie
    /// exacte (`energie + energie_corps`), sans toucher au réservoir. Renvoie
    /// son paquet autonome ainsi que sa pose d'origine (pour annulation sûre).
    pub(crate) fn extraire_creature_par_id(
        &mut self,
        id: Identifiant,
        nom_ilot: &str,
        cooldown_pas: u32,
    ) -> Option<(CreatureExportee, Vec2, f32, Vec2)> {
        let rang = self.creatures.binary_search_by_key(&id, |c| c.id).ok()?;
        let creature = &mut self.creatures[rang];
        if creature.morte {
            return None;
        }
        let pos = creature.corps.position;
        let orientation = creature.corps.orientation;
        let vitesse = creature.corps.vitesse;
        let mut export = CreatureExportee::depuis_creature(creature, nom_ilot.to_string());
        export.cooldown_migration = cooldown_pas;
        let obj_lache = creature.objet_porte.take();
        creature.morte = true;
        if let Some(id_obj) = obj_lache
            && let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj)
        {
            obj.porteur = None;
            obj.position = pos;
        }
        self.morts_en_attente = true;
        self.compacter();
        Some((export, pos, orientation, vitesse))
    }

    /// Position aléatoire libre d'obstacle pour un corps de ce rayon (usage
    /// interne pour les transferts manuels).
    pub(crate) fn position_libre_au_hasard(&mut self, rayon: f32) -> Vec2 {
        self.position_de_corps_au_hasard(rayon)
    }

    /// Importe manuellement une créature depuis son format autonome.
    ///
    /// L'énergie (`energie_initiale + energie_corps`) est prélevée dans le
    /// `reservoir` tampon de ce monde, pour préserver son cycle fermé sans
    /// affamer les créatures déjà vivantes. Échoue proprement si le génome est
    /// invalide, si la population maximale est atteinte ou si le réservoir est
    /// insuffisant.
    pub fn importer_creature_manuelle(
        &mut self,
        export: &CreatureExportee,
    ) -> Result<Identifiant, String> {
        export.valider()?;
        if self.config.evolution.actif
            && self.creatures.len() >= self.config.evolution.population_max as usize
        {
            return Err("population maximale atteinte dans cet îlot".to_string());
        }
        let c = &self.config.creatures;
        let cout = Energie::depuis_unites(c.energie_initiale) + export.genome.energie_corps(c);
        if self.reservoir < cout {
            return Err(format!(
                "réservoir tampon insuffisant ({:.1} disponible, {:.1} requis)",
                self.reservoir.en_unites(),
                cout.en_unites()
            ));
        }
        let position =
            self.position_de_corps_au_hasard_pour(export.genome.rayon, export.genome.aquatique);
        let id = self.nouvel_identifiant();
        let cout_cerveau = self.prix_cerveau(&export.genome);
        let mut creature = Creature::depuis_genome_complet_v2(
            id,
            position,
            export.orientation,
            export.genome.clone(),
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
            rng::deriver(self.config.graine, id),
        )
        .map_err(|e| format!("génome invalide : {e}"))?;
        if self.config.vie_interieure.actif
            && let Some(etats) = &export.etats_internes
            && etats.len() >= 3
        {
            creature.faim = etats[0].clamp(0.0, 1.0);
            creature.peur = etats[1].clamp(0.0, 1.0);
            creature.fatigue = etats[2].clamp(0.0, 1.0);
        }
        if self.config.vie_interieure.memoire_recurrente
            && let Some(caches) = &export.etats_caches
            && caches.len() == creature.etats_caches.len()
        {
            for (dst, &src) in creature.etats_caches.iter_mut().zip(caches) {
                *dst = src.clamp(-1.0, 1.0);
            }
        }
        if let Some(delta) = &export.memoire_delta
            && let Some(mem) = crate::flore::MemoireDelta::depuis_tranche(delta)
        {
            creature.memoire_delta = mem;
        }
        creature.origine = OrigineCreature::Depart;
        creature.generation = export.generation;
        if export.fondateur != 0 {
            creature.fondateur = export.fondateur;
        }
        creature.ilot_origine = export.code_ilot_origine;
        creature.cout_cerveau = cout_cerveau;
        self.reservoir -= creature.energie_totale();
        self.inscrire(creature);
        Ok(id)
    }

    /// Extrait les créatures vivantes prêtes à migrer (sans cooldown) qui se
    /// trouvent dans la bande frontière d'une règle active et s'orientent vers
    /// l'extérieur. Les migrants emportent leur énergie exacte hors du monde.
    pub(crate) fn extraire_migrants(
        &mut self,
        nom_ilot: &str,
        regles: &mut [RegleSortie],
        cooldown_pas: u32,
    ) -> Vec<MigrantExtrait> {
        const MARGE_BANDE: f32 = 2.0;
        let largeur = self.config.largeur;
        let hauteur = self.config.hauteur;
        let mut extraits = Vec::new();

        for creature in &mut self.creatures {
            if creature.morte || creature.cooldown_migration > 0 {
                continue;
            }
            let pos = creature.corps.position;
            let vel = creature.corps.vitesse;
            let dir = Vec2::depuis_angle(creature.corps.orientation);
            let bande = creature.corps.rayon + MARGE_BANDE;

            let mut choix: Option<(usize, f32)> = None;
            for regle in regles.iter_mut() {
                if regle.debit_restant == 0 {
                    continue;
                }
                let dans_bord = match regle.bord {
                    Bord::Nord => {
                        pos.y >= hauteur - bande && (dir.y > 0.0 || vel.y > 0.0) && {
                            let t = (pos.x / largeur).clamp(0.0, 1.0);
                            t >= regle.t_min && t <= regle.t_max
                        }
                    }
                    Bord::Sud => {
                        pos.y <= bande && (dir.y < 0.0 || vel.y < 0.0) && {
                            let t = (pos.x / largeur).clamp(0.0, 1.0);
                            t >= regle.t_min && t <= regle.t_max
                        }
                    }
                    Bord::Est => {
                        pos.x >= largeur - bande && (dir.x > 0.0 || vel.x > 0.0) && {
                            let t = (pos.y / hauteur).clamp(0.0, 1.0);
                            t >= regle.t_min && t <= regle.t_max
                        }
                    }
                    Bord::Ouest => {
                        pos.x <= bande && (dir.x < 0.0 || vel.x < 0.0) && {
                            let t = (pos.y / hauteur).clamp(0.0, 1.0);
                            t >= regle.t_min && t <= regle.t_max
                        }
                    }
                };
                if dans_bord {
                    let t = match regle.bord {
                        Bord::Nord | Bord::Sud => (pos.x / largeur).clamp(0.0, 1.0),
                        Bord::Est | Bord::Ouest => (pos.y / hauteur).clamp(0.0, 1.0),
                    };
                    regle.debit_restant -= 1;
                    choix = Some((regle.rang_lien, t));
                    break;
                }
            }

            if let Some((rang_lien, t)) = choix {
                let mut migrant = CreatureExportee::depuis_creature(creature, nom_ilot.to_string());
                migrant.cooldown_migration = cooldown_pas;
                if let Some(id_obj) = creature.objet_porte.take()
                    && let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj)
                {
                    obj.porteur = None;
                    obj.position = pos;
                }
                if let Some(id_obj) = creature.objet_physique_porte.take()
                    && let Some(obj) = self.objets_physiques.iter_mut().find(|o| o.id == id_obj)
                {
                    obj.porteur = None;
                    obj.position = pos;
                }
                creature.morte = true;
                self.morts_en_attente = true;
                extraits.push(MigrantExtrait {
                    rang_lien,
                    t,
                    migrant,
                });
            }
        }

        if !extraits.is_empty() {
            self.compacter();
        }
        extraits
    }

    /// Accueille un migrant naturel depuis une file de passage. Le migrant
    /// apporte son énergie exacte (`energie + energie_corps`) sans toucher au
    /// réservoir. Renvoie `Err(Box<migrant>)` si l'îlot est déjà à
    /// `population_max`.
    pub(crate) fn accueillir_migrant(
        &mut self,
        migrant: CreatureExportee,
        position: Vec2,
        orientation: f32,
        vitesse: Vec2,
    ) -> Result<Identifiant, Box<CreatureExportee>> {
        if self.config.evolution.actif
            && self.creatures.len() >= self.config.evolution.population_max as usize
        {
            return Err(Box::new(migrant));
        }
        let pos_effective = if self.touche_un_obstacle_pour(
            position,
            migrant.genome.rayon,
            migrant.genome.aquatique,
        ) {
            self.position_de_corps_au_hasard_pour(migrant.genome.rayon, migrant.genome.aquatique)
        } else {
            position
        };
        let id = self.nouvel_identifiant();
        let cout_cerveau = self.prix_cerveau(&migrant.genome);
        let Ok(mut creature) = Creature::depuis_genome_complet_v2(
            id,
            pos_effective,
            orientation,
            migrant.genome.clone(),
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
            rng::deriver(self.config.graine, id),
        ) else {
            return Err(Box::new(migrant));
        };
        if self.config.vie_interieure.actif
            && let Some(etats) = &migrant.etats_internes
            && etats.len() >= 3
        {
            creature.faim = etats[0].clamp(0.0, 1.0);
            creature.peur = etats[1].clamp(0.0, 1.0);
            creature.fatigue = etats[2].clamp(0.0, 1.0);
        }
        if self.config.vie_interieure.memoire_recurrente
            && let Some(caches) = &migrant.etats_caches
            && caches.len() == creature.etats_caches.len()
        {
            for (dst, &src) in creature.etats_caches.iter_mut().zip(caches) {
                *dst = src.clamp(-1.0, 1.0);
            }
        }
        if let Some(delta) = &migrant.memoire_delta
            && let Some(mem) = crate::flore::MemoireDelta::depuis_tranche(delta)
        {
            creature.memoire_delta = mem;
        }
        creature.origine = OrigineCreature::Depart;
        creature.generation = migrant.generation;
        creature.age = migrant.age;
        creature.fondateur = if migrant.fondateur != 0 {
            migrant.fondateur
        } else {
            id
        };
        creature.ilot_origine = migrant.code_ilot_origine;
        creature.cooldown_migration = migrant.cooldown_migration;
        creature.cout_cerveau = cout_cerveau;
        creature.energie = Energie(migrant.energie_milliemes);
        creature.energie_corps = Energie(migrant.energie_corps_milliemes);
        creature.energie_transportee = Energie(migrant.energie_transportee_milliemes);
        creature.corps.vitesse = vitesse;
        if self.config.croissance.active() {
            let facteur = self
                .config
                .croissance
                .facteur(migrant.age as f32 * self.config.pas_de_temps);
            if facteur < 1.0 {
                creature.prendre_taille(facteur);
                creature.en_croissance = true;
            }
        }
        self.inscrire(creature);
        Ok(id)
    }
}
