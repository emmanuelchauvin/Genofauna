//! Cerveau : un réseau de neurones reliés par des câbles pondérés.
//!
//! Structure générique qui servira à l'évolution (étape 5) :
//! - des neurones d'**entrée**, un par sortie de capteur (œil × canal) ;
//! - des neurones de **sortie**, un par commande d'organe (déplaceur) ;
//! - des **câbles** `(source, cible, poids)` ;
//! - un **biais** par neurone de sortie.
//!
//! Numérotation des neurones : les entrées d'abord (`0 .. nombre_entrees`),
//! puis les sorties (`nombre_entrees .. nombre_entrees + nombre_sorties`).
//! Des neurones cachés pourront être numérotés ensuite sans rien casser ;
//! il n'y en a pas à l'étape 3.
//!
//! Évaluation : `sortie = borner(biais + Σ poids × entrée, 0, 1)`.

/// Connexion pondérée entre deux neurones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cable {
    /// Neurone de départ (une entrée, à cette étape).
    pub source: usize,
    /// Neurone d'arrivée (une sortie, à cette étape).
    pub cible: usize,
    pub poids: f32,
}

/// Réseau de neurones d'une créature.
#[derive(Debug, Clone, PartialEq)]
pub struct Cerveau {
    pub nombre_entrees: usize,
    pub nombre_sorties: usize,
    pub cables: Vec<Cable>,
    /// Un biais par neurone de sortie.
    pub biais: Vec<f32>,
}

/// Poids des câbles du cerveau de Braitenberg.
pub const POIDS_BRAITENBERG: f32 = 1.0;
/// Biais des déplaceurs du cerveau de Braitenberg : la créature avance et
/// explore même sans rien voir.
pub const BIAIS_BRAITENBERG: f32 = 0.3;

impl Cerveau {
    /// Cerveau sans câble, de biais nuls : toutes les sorties valent 0.
    pub fn vide(nombre_entrees: usize, nombre_sorties: usize) -> Self {
        Self {
            nombre_entrees,
            nombre_sorties,
            cables: Vec::new(),
            biais: vec![0.0; nombre_sorties],
        }
    }

    /// Numéro du neurone de la sortie `k`.
    pub fn neurone_sortie(&self, k: usize) -> usize {
        self.nombre_entrees + k
    }

    /// Ajoute un câble d'une entrée vers une sortie.
    ///
    /// # Panics
    /// Si `entree` ou `sortie` n'existe pas (erreur de construction, pas une
    /// situation de simulation).
    pub fn relier(&mut self, entree: usize, sortie: usize, poids: f32) {
        assert!(entree < self.nombre_entrees, "entrée {entree} inexistante");
        assert!(sortie < self.nombre_sorties, "sortie {sortie} inexistante");
        let cible = self.neurone_sortie(sortie);
        self.cables.push(Cable {
            source: entree,
            cible,
            poids,
        });
    }

    /// Cerveau de Braitenberg pour le corps fixe (2 yeux, 2 déplaceurs, un
    /// canal) : câblage **croisé excitateur**. L'œil gauche (entrée 0)
    /// commande le déplaceur droit (sortie 1) et l'œil droit (entrée 1) le
    /// déplaceur gauche (sortie 0) ; poids 1, biais 0,3. La créature tourne
    /// vers la nourriture et fonce dessus.
    pub fn braitenberg() -> Self {
        let mut cerveau = Self::vide(2, 2);
        cerveau.relier(0, 1, POIDS_BRAITENBERG);
        cerveau.relier(1, 0, POIDS_BRAITENBERG);
        cerveau.biais = vec![BIAIS_BRAITENBERG; 2];
        cerveau
    }

    /// Calcule les sorties à partir des entrées.
    ///
    /// `entrees` doit avoir `nombre_entrees` valeurs et `sorties`
    /// `nombre_sorties` places.
    pub fn evaluer(&self, entrees: &[f32], sorties: &mut [f32]) {
        debug_assert_eq!(entrees.len(), self.nombre_entrees);
        debug_assert_eq!(sorties.len(), self.nombre_sorties);
        sorties.copy_from_slice(&self.biais);
        for cable in &self.cables {
            // Pas de neurone caché à cette étape : une source est une
            // entrée, une cible est une sortie.
            if cable.source < self.nombre_entrees && cable.cible >= self.nombre_entrees {
                sorties[cable.cible - self.nombre_entrees] += cable.poids * entrees[cable.source];
            }
        }
        for sortie in sorties.iter_mut() {
            *sortie = sortie.clamp(0.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluation_biais_plus_somme_ponderee_bornee() {
        let mut c = Cerveau::vide(2, 2);
        c.relier(0, 0, 0.5);
        c.relier(1, 0, 0.25);
        c.relier(1, 1, -2.0);
        c.biais = vec![0.1, 0.5];
        let mut sorties = [0.0; 2];
        c.evaluer(&[0.4, 0.8], &mut sorties);
        assert!((sorties[0] - (0.1 + 0.2 + 0.2)).abs() < 1e-6);
        assert_eq!(sorties[1], 0.0, "borné à 0");
        c.evaluer(&[10.0, 0.0], &mut sorties);
        assert_eq!(sorties[0], 1.0, "borné à 1");
    }

    #[test]
    fn braitenberg_croise_les_cables() {
        let c = Cerveau::braitenberg();
        let mut sorties = [0.0; 2];
        c.evaluer(&[0.0, 0.0], &mut sorties);
        assert_eq!(sorties, [0.3, 0.3], "le biais fait avancer");
        // Nourriture vue par l'œil gauche : le déplaceur droit pousse plus.
        c.evaluer(&[0.5, 0.0], &mut sorties);
        assert_eq!(sorties, [0.3, 0.8]);
    }

    #[test]
    fn un_cerveau_vide_ne_commande_rien() {
        let mut sorties = [9.0; 2];
        Cerveau::vide(2, 2).evaluer(&[1.0, 1.0], &mut sorties);
        assert_eq!(sorties, [0.0, 0.0]);
    }
}
