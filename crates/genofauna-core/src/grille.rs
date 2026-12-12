//! Grille spatiale uniforme : retrouver rapidement les entités proches.
//!
//! Le monde est découpé en cellules carrées de taille `taille_cellule`.
//! Chaque entité est rangée dans la cellule de son centre ; une requête ne
//! parcourt que les cellules qui peuvent contenir un voisin, au lieu de
//! toutes les entités du monde.

use crate::entites::Identifiant;
use crate::geometrie::Vec2;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Entree {
    id: Identifiant,
    position: Vec2,
    rayon: f32,
    /// Rang direct dans le tableau source (ex. `creatures`), ou `u32::MAX` si
    /// non renseigné. Évite les recherches binaires dans les boucles chaudes.
    rang: u32,
}

/// Grille spatiale couvrant le monde `[0, largeur] × [0, hauteur]`.
#[derive(Debug, Clone)]
pub struct GrilleSpatiale {
    taille_cellule: f32,
    colonnes: usize,
    lignes: usize,
    cellules: Vec<Vec<Entree>>,
    /// Plus grand rayon inséré depuis le dernier `vider()` : la recherche
    /// élargit sa zone de cette valeur pour ne manquer aucune entité dont le
    /// centre est dans une cellule voisine. Il n'est pas réduit lors d'un
    /// retrait (prudent, et sans effet sur le résultat).
    rayon_max: f32,
}

impl GrilleSpatiale {
    /// Crée une grille vide. `taille_cellule` doit être strictement positive
    /// (garanti par `ConfigMonde::valider`).
    pub fn new(largeur: f32, hauteur: f32, taille_cellule: f32) -> Self {
        let colonnes = ((largeur / taille_cellule).ceil() as usize).max(1);
        let lignes = ((hauteur / taille_cellule).ceil() as usize).max(1);
        Self {
            taille_cellule,
            colonnes,
            lignes,
            cellules: vec![Vec::new(); colonnes * lignes],
            rayon_max: 0.0,
        }
    }

    /// Indice (colonne, ligne) de la cellule qui contient `position`. Une
    /// position hors du monde est ramenée dans la cellule de bord la plus proche.
    fn coordonnees(&self, position: Vec2) -> (usize, usize) {
        let borner = |valeur: f32, max: usize| -> usize {
            let indice = (valeur / self.taille_cellule).floor();
            if indice.is_nan() || indice < 0.0 {
                0
            } else {
                (indice as usize).min(max - 1)
            }
        };
        (
            borner(position.x, self.colonnes),
            borner(position.y, self.lignes),
        )
    }

    fn indice(&self, colonne: usize, ligne: usize) -> usize {
        ligne * self.colonnes + colonne
    }

    /// Retire toutes les entités.
    pub fn vider(&mut self) {
        for cellule in &mut self.cellules {
            cellule.clear();
        }
        self.rayon_max = 0.0;
    }

    /// Ajoute une entité (disque de centre `position` et de rayon `rayon`).
    pub fn inserer(&mut self, id: Identifiant, position: Vec2, rayon: f32) {
        self.inserer_avec_rang(id, position, rayon, u32::MAX);
    }

    /// Comme `inserer`, en mémorisant aussi le `rang` direct de l'entité dans
    /// son tableau source (pour éviter une recherche binaire par identifiant).
    pub fn inserer_avec_rang(&mut self, id: Identifiant, position: Vec2, rayon: f32, rang: u32) {
        let (colonne, ligne) = self.coordonnees(position);
        let indice = self.indice(colonne, ligne);
        self.cellules[indice].push(Entree {
            id,
            position,
            rayon,
            rang,
        });
        self.rayon_max = self.rayon_max.max(rayon);
    }

    /// Retire l'entité `id`, insérée à `position`. Renvoie `false` si elle
    /// n'y était pas.
    pub fn retirer(&mut self, id: Identifiant, position: Vec2) -> bool {
        let (colonne, ligne) = self.coordonnees(position);
        let indice = self.indice(colonne, ligne);
        let cellule = &mut self.cellules[indice];
        match cellule.iter().position(|entree| entree.id == id) {
            Some(rang) => {
                cellule.remove(rang);
                true
            }
            None => false,
        }
    }

    /// Identifiants de toutes les entités dont le disque touche le disque de
    /// recherche (centre `position`, rayon `rayon`), triés par identifiant.
    pub fn voisins(&self, position: Vec2, rayon: f32) -> Vec<Identifiant> {
        let mut resultat = Vec::new();
        self.voisins_dans(position, rayon, &mut resultat);
        resultat
    }

    /// Comme `voisins`, mais écrit dans `resultat` (vidé au préalable) pour
    /// réutiliser la même mémoire d'une requête à l'autre.
    pub fn voisins_dans(&self, position: Vec2, rayon: f32, resultat: &mut Vec<Identifiant>) {
        resultat.clear();
        let portee = rayon + self.rayon_max;
        let (colonne_min, ligne_min) = self.coordonnees(position - Vec2::new(portee, portee));
        let (colonne_max, ligne_max) = self.coordonnees(position + Vec2::new(portee, portee));
        for ligne in ligne_min..=ligne_max {
            for colonne in colonne_min..=colonne_max {
                for entree in &self.cellules[self.indice(colonne, ligne)] {
                    let contact = rayon + entree.rayon;
                    if (entree.position - position).norme_carre() <= contact * contact {
                        resultat.push(entree.id);
                    }
                }
            }
        }
        // Les identifiants sont uniques : un tri instable est déterministe.
        resultat.sort_unstable();
    }

    /// Appelle `visiter(position, rang)` pour toute entité dont le **centre**
    /// est dans la boîte `[min, max]` et à au plus `portee` de `centre` (sans
    /// tri ni allocation : idéal pour la perception dans un cône).
    pub fn parcourir_dans_boite(
        &self,
        min: Vec2,
        max: Vec2,
        centre: Vec2,
        portee: f32,
        mut visiter: impl FnMut(Vec2, u32),
    ) {
        let portee_carre = portee * portee;
        let (colonne_min, ligne_min) = self.coordonnees(min);
        let (colonne_max, ligne_max) = self.coordonnees(max);
        for ligne in ligne_min..=ligne_max {
            let debut_ligne = ligne * self.colonnes;
            for colonne in colonne_min..=colonne_max {
                for entree in &self.cellules[debut_ligne + colonne] {
                    if (entree.position - centre).norme_carre() <= portee_carre {
                        visiter(entree.position, entree.rang);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng;
    use rand::RngExt;

    #[test]
    fn voisins_identiques_a_une_recherche_brute() {
        let (largeur, hauteur) = (100.0, 60.0);
        let mut generateur = rng::creer(123);
        let mut grille = GrilleSpatiale::new(largeur, hauteur, 4.0);
        let mut entites = Vec::new();
        for id in 1..=500u64 {
            let position = Vec2::new(
                generateur.random_range(0.0..largeur),
                generateur.random_range(0.0..hauteur),
            );
            let rayon = generateur.random_range(0.2..3.0);
            grille.inserer(id, position, rayon);
            entites.push((id, position, rayon));
        }

        for _ in 0..1000 {
            // Quelques requêtes débordent volontairement du monde.
            let position = Vec2::new(
                generateur.random_range(-5.0..largeur + 5.0),
                generateur.random_range(-5.0..hauteur + 5.0),
            );
            let rayon = generateur.random_range(0.0..10.0);
            let brute: Vec<Identifiant> = entites
                .iter()
                .filter(|(_, p, r)| (*p - position).norme_carre() <= (rayon + r) * (rayon + r))
                .map(|(id, _, _)| *id)
                .collect();
            assert_eq!(grille.voisins(position, rayon), brute);
        }
    }

    #[test]
    fn retirer_puis_vider() {
        let mut grille = GrilleSpatiale::new(20.0, 20.0, 4.0);
        grille.inserer(1, Vec2::new(5.0, 5.0), 0.5);
        grille.inserer(2, Vec2::new(5.5, 5.0), 0.5);
        assert_eq!(grille.voisins(Vec2::new(5.0, 5.0), 1.0), vec![1, 2]);
        assert!(grille.retirer(1, Vec2::new(5.0, 5.0)));
        assert!(!grille.retirer(1, Vec2::new(5.0, 5.0)));
        assert_eq!(grille.voisins(Vec2::new(5.0, 5.0), 1.0), vec![2]);
        grille.vider();
        assert!(grille.voisins(Vec2::new(5.0, 5.0), 100.0).is_empty());
    }

    #[test]
    fn une_position_hors_du_monde_est_rangee_au_bord() {
        let mut grille = GrilleSpatiale::new(20.0, 20.0, 4.0);
        grille.inserer(7, Vec2::new(-0.5, 20.5), 1.0);
        assert_eq!(grille.voisins(Vec2::new(0.0, 20.0), 0.0), vec![7]);
    }
}
