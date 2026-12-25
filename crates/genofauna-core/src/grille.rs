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

/// Entrée d'un corps mobile stockée dans une [`GrillePlate`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct EntreeCorps {
    pub id: Identifiant,
    pub position: Vec2,
    pub rayon: f32,
    /// Rang direct dans `creatures`, ou `u32::MAX` pour une bille.
    pub rang: u32,
}

/// Grille spatiale plate (stockage contigu CSR) : reconstruite en bloc en O(N)
/// sans aucun `Vec` par cellule ni allocation après le premier pas. Idéale
/// pour la mémoire cache L1 dans les boucles chaudes de perception et de
/// collisions.
#[derive(Debug, Clone)]
pub(crate) struct GrillePlate<T: Copy> {
    inv_taille_cellule: f32,
    colonnes: usize,
    lignes: usize,
    rayon_max: f32,
    compteurs: Vec<u32>,
    debuts: Vec<u32>,
    tampon: Vec<(u32, T)>,
    entrees: Vec<T>,
}

impl<T: Copy> GrillePlate<T> {
    pub fn new(largeur: f32, hauteur: f32, taille_cellule: f32) -> Self {
        let colonnes = ((largeur / taille_cellule).ceil() as usize).max(1);
        let lignes = ((hauteur / taille_cellule).ceil() as usize).max(1);
        let nb = colonnes * lignes;
        Self {
            inv_taille_cellule: 1.0 / taille_cellule,
            colonnes,
            lignes,
            rayon_max: 0.0,
            compteurs: vec![0; nb],
            debuts: vec![0; nb + 1],
            tampon: Vec::new(),
            entrees: Vec::new(),
        }
    }

    #[inline]
    fn coordonnees(&self, position: Vec2) -> (usize, usize) {
        let borner = |valeur: f32, max: usize| -> usize {
            let indice = (valeur * self.inv_taille_cellule).floor();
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

    /// Reconstruit la grille en bloc à partir d'un itérateur `(position, valeur)`.
    pub fn reconstruire(&mut self, rayon_max: f32, elements: impl Iterator<Item = (Vec2, T)>) {
        self.rayon_max = rayon_max;
        self.compteurs.fill(0);
        self.tampon.clear();

        let colonnes = self.colonnes;
        for (pos, val) in elements {
            let (col, lig) = self.coordonnees(pos);
            let cell = lig * colonnes + col;
            self.compteurs[cell] += 1;
            self.tampon.push((cell as u32, val));
        }

        let mut cumul = 0u32;
        for (i, &c) in self.compteurs.iter().enumerate() {
            self.debuts[i] = cumul;
            cumul += c;
        }
        self.debuts[self.compteurs.len()] = cumul;

        let total = cumul as usize;
        if total == 0 {
            self.entrees.clear();
            return;
        }
        let premier = self.tampon[0].1;
        self.entrees.resize(total, premier);
        let nb_cellules = self.compteurs.len();
        self.compteurs.copy_from_slice(&self.debuts[..nb_cellules]);

        for &(cell, val) in &self.tampon {
            let c = cell as usize;
            let pos = self.compteurs[c] as usize;
            self.entrees[pos] = val;
            self.compteurs[c] = (pos + 1) as u32;
        }
    }

    /// Indique si la grille ne contient aucune entrée.
    #[inline]
    pub fn est_vide(&self) -> bool {
        self.entrees.is_empty()
    }

    /// Parcourt toutes les entrées situées dans les cellules touchant la boîte
    /// `[min ; max]`, en lecture séquentielle contiguë.
    #[inline]
    pub fn parcourir_boite(&self, min: Vec2, max: Vec2, mut visiter: impl FnMut(&T)) {
        if self.entrees.is_empty() {
            return;
        }
        let (colonne_min, ligne_min) = self.coordonnees(min);
        let (colonne_max, ligne_max) = self.coordonnees(max);
        let colonnes = self.colonnes;
        for ligne in ligne_min..=ligne_max {
            let debut_ligne = ligne * colonnes;
            let i_debut = self.debuts[debut_ligne + colonne_min] as usize;
            let i_fin = self.debuts[debut_ligne + colonne_max + 1] as usize;
            for entree in &self.entrees[i_debut..i_fin] {
                visiter(entree);
            }
        }
    }
}

impl GrillePlate<EntreeCorps> {
    /// Collecte `(id, rang)` des corps mobiles dont le disque touche le disque
    /// `(position, rayon)`, triés par `id` croissant.
    #[inline]
    pub fn voisins_rangs_dans(
        &self,
        position: Vec2,
        rayon: f32,
        resultat: &mut Vec<(Identifiant, u32)>,
    ) {
        resultat.clear();
        if self.entrees.is_empty() {
            return;
        }
        let portee = rayon + self.rayon_max;
        let min = position - Vec2::new(portee, portee);
        let max = position + Vec2::new(portee, portee);
        self.parcourir_boite(min, max, |entree| {
            let contact = rayon + entree.rayon;
            if (entree.position - position).norme_carre() <= contact * contact {
                resultat.push((entree.id, entree.rang));
            }
        });
        resultat.sort_unstable_by_key(|&(id, _)| id);
    }
}

/// Grille spatiale plate **Structure-of-Arrays (SoA)** pour les granules
/// (étape 17a) : stocke les coordonnées `xs`, `ys` et `especes` dans trois
/// tableaux contigus CSR par cellule afin de permettre le filtrage vectoriel
/// SIMD (`AVX2` / `SSE2`) par paquets de 8 ou 4 granules sans aucun padding.
#[derive(Debug, Clone)]
pub(crate) struct GrilleGranulesSoA {
    inv_taille_cellule: f32,
    colonnes: usize,
    lignes: usize,
    compteurs: Vec<u32>,
    debuts: Vec<u32>,
    tampon: Vec<(u32, f32, f32, u8)>,
    xs: Vec<f32>,
    ys: Vec<f32>,
    especes: Vec<u8>,
}

impl GrilleGranulesSoA {
    pub fn new(largeur: f32, hauteur: f32, taille_cellule: f32) -> Self {
        let colonnes = ((largeur / taille_cellule).ceil() as usize).max(1);
        let lignes = ((hauteur / taille_cellule).ceil() as usize).max(1);
        let nb = colonnes * lignes;
        Self {
            inv_taille_cellule: 1.0 / taille_cellule,
            colonnes,
            lignes,
            compteurs: vec![0; nb],
            debuts: vec![0; nb + 1],
            tampon: Vec::new(),
            xs: Vec::new(),
            ys: Vec::new(),
            especes: Vec::new(),
        }
    }

    #[inline]
    fn coordonnees(&self, position: Vec2) -> (usize, usize) {
        let borner = |valeur: f32, max: usize| -> usize {
            let indice = (valeur * self.inv_taille_cellule).floor();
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

    /// Reconstruit la grille SoA en bloc en O(N) sans allocation après le
    /// premier pas.
    pub fn reconstruire(&mut self, elements: impl Iterator<Item = (Vec2, u8)>) {
        self.compteurs.fill(0);
        self.tampon.clear();

        let colonnes = self.colonnes;
        for (pos, espece) in elements {
            let (col, lig) = self.coordonnees(pos);
            let cell = lig * colonnes + col;
            self.compteurs[cell] += 1;
            self.tampon.push((cell as u32, pos.x, pos.y, espece));
        }

        let mut cumul = 0u32;
        for (i, &c) in self.compteurs.iter().enumerate() {
            self.debuts[i] = cumul;
            cumul += c;
        }
        self.debuts[self.compteurs.len()] = cumul;

        let total = cumul as usize;
        if total == 0 {
            self.xs.clear();
            self.ys.clear();
            self.especes.clear();
            return;
        }
        self.xs.resize(total, 0.0);
        self.ys.resize(total, 0.0);
        self.especes.resize(total, 0);

        let nb_cellules = self.compteurs.len();
        self.compteurs.copy_from_slice(&self.debuts[..nb_cellules]);

        for &(cell, x, y, esp) in &self.tampon {
            let c = cell as usize;
            let pos = self.compteurs[c] as usize;
            self.xs[pos] = x;
            self.ys[pos] = y;
            self.especes[pos] = esp;
            self.compteurs[c] = (pos + 1) as u32;
        }
    }

    /// Parcourt chaque bande horizontale contiguë de cellules touchant la boîte
    /// `[min ; max]` en exposant directement les tranches `(xs, ys, especes)`.
    /// Si `inverser_lignes` est vrai, parcourt du nord vers le sud afin de
    /// visiter en premier les cellules proches d'un œil orienté vers le sud
    /// (accélère la coupe `r2_lim`, résultat bit à bit identique par
    /// commutativité de `max`).
    #[inline]
    pub fn parcourir_tranches_boite(
        &self,
        min: Vec2,
        max: Vec2,
        inverser_lignes: bool,
        mut visiter: impl FnMut(&[f32], &[f32], &[u8]),
    ) {
        if self.xs.is_empty() {
            return;
        }
        let (colonne_min, ligne_min) = self.coordonnees(min);
        let (colonne_max, ligne_max) = self.coordonnees(max);
        let colonnes = self.colonnes;
        if inverser_lignes {
            for ligne in (ligne_min..=ligne_max).rev() {
                let debut_ligne = ligne * colonnes;
                let i_debut = self.debuts[debut_ligne + colonne_min] as usize;
                let i_fin = self.debuts[debut_ligne + colonne_max + 1] as usize;
                if i_debut < i_fin {
                    visiter(
                        &self.xs[i_debut..i_fin],
                        &self.ys[i_debut..i_fin],
                        &self.especes[i_debut..i_fin],
                    );
                }
            }
        } else {
            for ligne in ligne_min..=ligne_max {
                let debut_ligne = ligne * colonnes;
                let i_debut = self.debuts[debut_ligne + colonne_min] as usize;
                let i_fin = self.debuts[debut_ligne + colonne_max + 1] as usize;
                if i_debut < i_fin {
                    visiter(
                        &self.xs[i_debut..i_fin],
                        &self.ys[i_debut..i_fin],
                        &self.especes[i_debut..i_fin],
                    );
                }
            }
        }
    }
}

/// Grille spatiale couvrant le monde `[0, largeur] × [0, hauteur]`.
#[derive(Debug, Clone)]
pub struct GrilleSpatiale {
    inv_taille_cellule: f32,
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
            inv_taille_cellule: 1.0 / taille_cellule,
            colonnes,
            lignes,
            cellules: vec![Vec::new(); colonnes * lignes],
            rayon_max: 0.0,
        }
    }

    /// Indice (colonne, ligne) de la cellule qui contient `position`. Une
    /// position hors du monde est ramenée dans la cellule de bord la plus proche.
    #[inline]
    fn coordonnees(&self, position: Vec2) -> (usize, usize) {
        let borner = |valeur: f32, max: usize| -> usize {
            let indice = (valeur * self.inv_taille_cellule).floor();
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
                cellule.swap_remove(rang);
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
