//! Créature : un corps (plan d'organes + corps physique) et un cerveau,
//! construits depuis son **génome** ; un pilote (cerveau ou hasard) ; de
//! l'énergie.

use crate::cerveau::Cerveau;
use crate::config::{ConfigCreatures, TypeCerveau};
use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::genome::{ErreurGenome, Genome};
use crate::geometrie::Vec2;
use crate::organes::{PlanCorps, TypeOrgane};
use crate::perception::CANAUX;
use crate::physique::CorpsPhysique;
use crate::rng::Generateur;

/// Ce qui décide des commandes des déplaceurs.
#[derive(Debug, Clone, PartialEq)]
pub enum Pilote {
    /// Le réseau de neurones décrit par le génome.
    Cerveau(Cerveau),
    /// Une commande aléatoire dans `[0, 1]` par déplaceur, tirée à chaque
    /// pas avec le générateur de la créature (témoin).
    Hasard,
}

/// Une créature vivante.
#[derive(Debug, Clone)]
pub struct Creature {
    pub id: Identifiant,
    /// Le génome dont la créature est faite.
    pub genome: Genome,
    pub corps: CorpsPhysique,
    pub plan: PlanCorps,
    pub pilote: Pilote,
    /// Énergie de réserve : se dépense, se gagne en mangeant. À zéro, la
    /// créature meurt.
    pub energie: Energie,
    /// Énergie immobilisée dans le corps, rendue sous forme de carcasse à
    /// la mort.
    pub energie_corps: Energie,
    /// Métabolisme, par seconde (selon la taille du corps).
    pub cout_corps: f32,
    /// Coût de tous les yeux, par seconde (selon leur portée et leur
    /// ouverture).
    pub cout_yeux: f32,
    /// Âge, en pas.
    pub age: u64,
    pub granules_mangees: u64,
    pub energie_mangee: Energie,
    /// Sous-générateur propre : `rng::deriver(graine, id)`.
    pub generateur: Generateur,
    /// Dernières entrées du cerveau (œil × canal).
    pub entrees: Vec<f32>,
    /// Dernières commandes des déplaceurs, dans `[0, 1]`.
    pub commandes: Vec<f32>,
    /// Morte pendant le pas en cours : retirée lors du compactage.
    pub morte: bool,
}

impl Creature {
    /// Crée une créature depuis son génome, avec `energie_initiale` en
    /// réserve. Avec `hasard`, les commandes sont tirées au hasard au lieu
    /// d'être calculées par le cerveau (témoin de l'étape 3).
    ///
    /// Refusé si le génome ne se traduit pas en cerveau valide.
    pub fn depuis_genome(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        config: &ConfigCreatures,
        generateur: Generateur,
    ) -> Result<Self, ErreurGenome> {
        let phenotype = genome.phenotype(config)?;
        let plan = phenotype.plan;
        let mut corps = CorpsPhysique::new(position, phenotype.masse, phenotype.rayon);
        corps.orientation = orientation;
        let entrees = vec![0.0; plan.nombre(TypeOrgane::Oeil) * CANAUX.len()];
        let commandes = vec![0.0; plan.nombre(TypeOrgane::Deplaceur)];
        let pilote = if hasard {
            Pilote::Hasard
        } else {
            Pilote::Cerveau(phenotype.cerveau)
        };
        Ok(Self {
            id,
            genome,
            corps,
            plan,
            pilote,
            energie: Energie::depuis_unites(config.energie_initiale),
            energie_corps: phenotype.energie_corps,
            cout_corps: phenotype.cout_corps,
            cout_yeux: phenotype.cout_yeux,
            age: 0,
            granules_mangees: 0,
            energie_mangee: Energie::ZERO,
            generateur,
            entrees,
            commandes,
            morte: false,
        })
    }

    /// Crée une créature de l'étape 3, au corps fixe, selon le type de
    /// cerveau (`braitenberg`, `hasard` ou `immobile`).
    pub fn depuis_type(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        config: &ConfigCreatures,
        type_cerveau: TypeCerveau,
        generateur: Generateur,
    ) -> Self {
        Self::depuis_genome(
            id,
            position,
            orientation,
            Genome::pour_type(type_cerveau, config),
            type_cerveau == TypeCerveau::Hasard,
            config,
            generateur,
        )
        .expect("les génomes de l'étape 3 sont valides")
    }

    /// Énergie totale portée par la créature : réserve + corps.
    pub fn energie_totale(&self) -> Energie {
        self.energie + self.energie_corps
    }

    /// Position d'un point du repère local, dans le repère du monde.
    pub fn vers_monde(&self, local: Vec2) -> Vec2 {
        self.corps.position + local.tourner(self.corps.orientation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng;

    #[test]
    fn une_creature_de_l_etape_3_garde_son_corps_et_ses_couts() {
        let c = ConfigCreatures::default();
        let creature = Creature::depuis_type(
            1,
            Vec2::new(10.0, 10.0),
            0.0,
            &c,
            TypeCerveau::Braitenberg,
            rng::deriver(1, 1),
        );
        assert_eq!(
            creature.plan,
            PlanCorps::fixe(c.rayon, c.angle_oeil, c.portee_oeil, c.demi_angle_oeil)
        );
        assert_eq!(creature.pilote, Pilote::Cerveau(Cerveau::braitenberg()));
        assert_eq!(creature.corps.masse, c.masse);
        assert_eq!(creature.corps.rayon, c.rayon);
        assert_eq!(creature.energie, Energie::depuis_unites(c.energie_initiale));
        assert_eq!(
            creature.energie_corps,
            Energie::depuis_unites(c.energie_corps)
        );
        assert_eq!(creature.cout_corps, c.cout_base);
        assert_eq!(creature.cout_yeux, c.cout_oeil * 2.0);
        assert_eq!(creature.entrees.len(), 2);
        assert_eq!(creature.commandes.len(), 2);
    }

    #[test]
    fn hasard_et_immobile_ont_le_meme_corps_sans_cable() {
        let c = ConfigCreatures::default();
        let creer = |type_cerveau| {
            Creature::depuis_type(1, Vec2::ZERO, 0.0, &c, type_cerveau, rng::deriver(1, 1))
        };
        let hasard = creer(TypeCerveau::Hasard);
        let immobile = creer(TypeCerveau::Immobile);
        assert_eq!(hasard.pilote, Pilote::Hasard);
        assert_eq!(immobile.pilote, Pilote::Cerveau(Cerveau::vide(2, 2)));
        assert_eq!(hasard.plan, immobile.plan);
        assert_eq!(hasard.genome, immobile.genome);
    }
}
