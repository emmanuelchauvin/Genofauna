//! Obstacles et fourrés (étape 5c, deuxième passage : les refuges).
//!
//! Un **fourré** est un enclos carré dont chaque côté est percé, en son
//! milieu, d'un **passage** étroit : une petite proie y entre, un prédateur
//! capable de la mordre reste dehors (voir `docs/Etape-5c-refuges.md` §2).
//! Le cœur découpe chaque fourré en 8 **obstacles** rectangulaires, alignés
//! sur les axes : le rectangle est le seul objet géométrique des collisions.
//!
//! Les obstacles arrêtent les corps (créatures et billes) et ne reçoivent
//! jamais de granule ; ils ne cachent rien à la vue.

use serde::{Deserialize, Serialize};

use crate::geometrie::Vec2;
use crate::physique::CorpsPhysique;

/// Un fourré, tel qu'il s'écrit dans la configuration (`[[fourres]]`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fourre {
    /// Centre de l'enclos `[x, y]`, en unités de monde.
    pub centre: [f32; 2],
    /// Côté extérieur de l'enclos (u).
    pub cote: f32,
    /// Épaisseur des murs (u).
    pub epaisseur: f32,
    /// Largeur du passage percé au milieu de chaque côté (u).
    pub passage: f32,
}

impl Fourre {
    /// Coin bas-gauche de l'enclos (extérieur).
    pub fn coin_min(&self) -> Vec2 {
        Vec2::new(
            self.centre[0] - self.cote / 2.0,
            self.centre[1] - self.cote / 2.0,
        )
    }

    /// Coin haut-droit de l'enclos (extérieur).
    pub fn coin_max(&self) -> Vec2 {
        Vec2::new(
            self.centre[0] + self.cote / 2.0,
            self.centre[1] + self.cote / 2.0,
        )
    }

    /// Les 8 obstacles du fourré : le mur du bas et celui du haut, chacun
    /// coupé en deux par son passage, sur toute la largeur ; puis le mur de
    /// gauche et celui de droite, entre les deux premiers, coupés de même.
    /// Les rectangles ne se chevauchent pas.
    pub fn rectangles(&self) -> [Rectangle; 8] {
        let (a, b) = (self.coin_min(), self.coin_max());
        let (cx, cy) = (self.centre[0], self.centre[1]);
        let (e, demi_passage) = (self.epaisseur, self.passage / 2.0);
        let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rectangle {
            min: Vec2::new(x0, y0),
            max: Vec2::new(x1, y1),
        };
        [
            // Bas.
            rect(a.x, a.y, cx - demi_passage, a.y + e),
            rect(cx + demi_passage, a.y, b.x, a.y + e),
            // Haut.
            rect(a.x, b.y - e, cx - demi_passage, b.y),
            rect(cx + demi_passage, b.y - e, b.x, b.y),
            // Gauche.
            rect(a.x, a.y + e, a.x + e, cy - demi_passage),
            rect(a.x, cy + demi_passage, a.x + e, b.y - e),
            // Droite.
            rect(b.x - e, a.y + e, b.x, cy - demi_passage),
            rect(b.x - e, cy + demi_passage, b.x, b.y - e),
        ]
    }

    /// Le point `p` est-il à l'intérieur de l'enclos, entre les murs (bord
    /// non compris) ? Sert aux mesures, sans effet sur la simulation.
    pub fn contient(&self, p: Vec2) -> bool {
        let (a, b) = (self.coin_min(), self.coin_max());
        let e = self.epaisseur;
        p.x > a.x + e && p.x < b.x - e && p.y > a.y + e && p.y < b.y - e
    }

    /// Les problèmes de ce fourré (le `rang` sert aux messages), dans un
    /// monde de `largeur` × `hauteur`.
    pub fn problemes(&self, rang: usize, largeur: f32, hauteur: f32) -> Vec<String> {
        let mut problemes = Vec::new();
        let nom = format!("fourres[{rang}]");
        let valeurs = [
            self.centre[0],
            self.centre[1],
            self.cote,
            self.epaisseur,
            self.passage,
        ];
        if valeurs.iter().any(|v| !v.is_finite()) {
            problemes.push(format!(
                "{nom} : toutes les valeurs doivent être des nombres finis"
            ));
            return problemes;
        }
        for (champ, valeur) in [
            ("cote", self.cote),
            ("epaisseur", self.epaisseur),
            ("passage", self.passage),
        ] {
            if valeur <= 0.0 {
                problemes.push(format!(
                    "{nom}.{champ} doit être strictement positif (valeur actuelle : {valeur})"
                ));
            }
        }
        if !problemes.is_empty() {
            return problemes;
        }
        let interieur = self.cote - 2.0 * self.epaisseur;
        if self.passage >= interieur {
            problemes.push(format!(
                "{nom}.passage ({}) doit être plus petit que le côté intérieur \
                 (cote − 2 × epaisseur = {interieur})",
                self.passage
            ));
        }
        let (a, b) = (self.coin_min(), self.coin_max());
        if a.x < 0.0 || a.y < 0.0 || b.x > largeur || b.y > hauteur {
            problemes.push(format!(
                "{nom} sort du monde : il va de ({}, {}) à ({}, {}), \
                 le monde de (0, 0) à ({largeur}, {hauteur})",
                a.x, a.y, b.x, b.y
            ));
        }
        problemes
    }

    /// Les enclos de deux fourrés se chevauchent-ils ? (Se toucher par un
    /// bord est permis.)
    pub fn chevauche(&self, autre: &Fourre) -> bool {
        let (a, b) = (self.coin_min(), self.coin_max());
        let (c, d) = (autre.coin_min(), autre.coin_max());
        a.x < d.x && c.x < b.x && a.y < d.y && c.y < b.y
    }
}

/// Un obstacle : un rectangle aligné sur les axes, de `min` (coin bas-gauche)
/// à `max` (coin haut-droit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rectangle {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rectangle {
    /// Point du rectangle le plus proche de `p` (`p` lui-même s'il est dedans).
    fn point_le_plus_proche(&self, p: Vec2) -> Vec2 {
        Vec2::new(
            p.x.clamp(self.min.x, self.max.x),
            p.y.clamp(self.min.y, self.max.y),
        )
    }

    /// Un disque de centre `centre` et de rayon `rayon` touche-t-il le
    /// rectangle (contact exact non compris) ?
    pub fn touche_disque(&self, centre: Vec2, rayon: f32) -> bool {
        (centre - self.point_le_plus_proche(centre)).norme_carre() < rayon * rayon
    }

    /// Repousse un corps qui chevauche le rectangle : il est replacé contre
    /// le rectangle, et sa vitesse dirigée vers lui est renvoyée, multipliée
    /// par `restitution`, comme contre les murs du monde. Un corps dont le
    /// centre est entré dans le rectangle sort par le côté le plus proche.
    pub fn repousser(&self, corps: &mut CorpsPhysique, restitution: f32) {
        let r = corps.rayon;
        let p = corps.position;
        let q = self.point_le_plus_proche(p);
        let ecart = p - q;
        let distance_carre = ecart.norme_carre();
        if distance_carre >= r * r {
            return;
        }
        let normale = if distance_carre > 0.0 {
            // Centre dehors : on recule le long de la ligne qui va du point
            // le plus proche au centre.
            let normale = ecart * (1.0 / distance_carre.sqrt());
            corps.position = q + normale * r;
            normale
        } else {
            // Centre dedans : sortie par le côté le plus proche.
            let sorties = [
                (p.x - self.min.x, Vec2::new(-1.0, 0.0)),
                (self.max.x - p.x, Vec2::new(1.0, 0.0)),
                (p.y - self.min.y, Vec2::new(0.0, -1.0)),
                (self.max.y - p.y, Vec2::new(0.0, 1.0)),
            ];
            let mut meilleure = sorties[0];
            for sortie in &sorties[1..] {
                if sortie.0 < meilleure.0 {
                    meilleure = *sortie;
                }
            }
            corps.position += meilleure.1 * (meilleure.0 + r);
            meilleure.1
        };
        let vers_le_rectangle = corps.vitesse.produit_scalaire(normale);
        if vers_le_rectangle < 0.0 {
            corps.vitesse -= normale * ((1.0 + restitution) * vers_le_rectangle);
        }
    }
}

/// Nombre maximal de passes de `repousser_des_obstacles`.
const PASSES_MAX: usize = 8;

/// Repousse un corps hors de tous les obstacles. Dans un passage trop
/// étroit, le corps touche deux coins à la fois : chacun le repousse un peu
/// vers l'autre ; une seule passe laisserait un reste de chevauchement qui,
/// pas après pas, ferait passer le corps. On recommence donc tant qu'il
/// touche un obstacle, au plus `PASSES_MAX` fois ; les deux poussées ayant
/// une composante vers l'arrière, le corps recule hors du passage.
pub fn repousser_des_obstacles(
    corps: &mut CorpsPhysique,
    obstacles: &[Rectangle],
    restitution: f32,
) {
    for _ in 0..PASSES_MAX {
        let mut touche = false;
        for obstacle in obstacles {
            if obstacle.touche_disque(corps.position, corps.rayon) {
                obstacle.repousser(corps, restitution);
                touche = true;
            }
        }
        if !touche {
            break;
        }
    }
}

/// Tous les obstacles d'une liste de fourrés, fourré par fourré.
pub fn obstacles_des_fourres(fourres: &[Fourre]) -> Vec<Rectangle> {
    fourres.iter().flat_map(|f| f.rectangles()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le fourré de la démo : 14 de côté, murs de 2, passage de 2,3.
    fn fourre_demo() -> Fourre {
        Fourre {
            centre: [25.0, 25.0],
            cote: 14.0,
            epaisseur: 2.0,
            passage: 2.3,
        }
    }

    fn aire(r: &Rectangle) -> f32 {
        (r.max.x - r.min.x) * (r.max.y - r.min.y)
    }

    #[test]
    fn un_fourre_se_decoupe_en_huit_murs_avec_quatre_passages() {
        let f = fourre_demo();
        let murs = f.rectangles();
        // Aire des murs = carré extérieur − carré intérieur − 4 passages.
        let attendue = 14.0 * 14.0 - 10.0 * 10.0 - 4.0 * 2.3 * 2.0;
        let totale: f32 = murs.iter().map(aire).sum();
        assert!((totale - attendue).abs() < 1e-3, "{totale} ≠ {attendue}");
        // Aucun chevauchement entre murs.
        for (i, a) in murs.iter().enumerate() {
            for b in &murs[i + 1..] {
                let chevauche = a.min.x < b.max.x
                    && b.min.x < a.max.x
                    && a.min.y < b.max.y
                    && b.min.y < a.max.y;
                assert!(!chevauche, "{a:?} chevauche {b:?}");
            }
        }
        // Le passage du bas : entre les deux murs du bas, 2,3 de large.
        assert!((murs[1].min.x - murs[0].max.x - 2.3).abs() < 1e-4);
        // Le passage de gauche : entre les deux murs de gauche.
        assert!((murs[5].min.y - murs[4].max.y - 2.3).abs() < 1e-4);
        // Le centre des passages est libre ; le milieu d'un mur ne l'est pas.
        let libre = |p: Vec2| murs.iter().all(|m| !m.touche_disque(p, 0.01));
        assert!(libre(Vec2::new(25.0, 19.0)), "passage du bas");
        assert!(libre(Vec2::new(19.0, 25.0)), "passage de gauche");
        assert!(libre(Vec2::new(25.0, 25.0)), "intérieur");
        assert!(!libre(Vec2::new(20.0, 19.0)), "mur du bas");
        // Intérieur : de 20 à 30 sur chaque axe, murs et passages exclus.
        assert!(f.contient(Vec2::new(25.0, 25.0)));
        assert!(f.contient(Vec2::new(20.5, 29.5)));
        assert!(!f.contient(Vec2::new(25.0, 19.0)), "dans le passage");
        assert!(!f.contient(Vec2::new(25.0, 10.0)), "dehors");
    }

    /// Une créature poussée vers le haut à travers le passage du bas :
    /// renvoie la hauteur atteinte après 3 s.
    fn traverser(rayon: f32) -> f32 {
        let f = fourre_demo();
        let murs = f.rectangles();
        let mut corps = CorpsPhysique::new(Vec2::new(25.0, 10.0), 1.0, rayon);
        let dt = 1.0 / 30.0;
        for _ in 0..90 {
            corps.force = Vec2::new(0.0, 20.0);
            corps.integrer(dt, 2.0, 4.0);
            repousser_des_obstacles(&mut corps, &murs, 0.3);
        }
        corps.position.y
    }

    #[test]
    fn une_petite_creature_passe_et_un_predateur_reste_dehors() {
        // Rayon 1,1 : diamètre 2,2 < 2,3, elle entre dans le fourré
        // (l'intérieur va de y = 20 à y = 30).
        assert!(traverser(1.1) > 21.0, "la petite créature doit entrer");
        // Rayon 1,25 : le plus petit prédateur qui puisse mordre une proie de
        // rayon 1 (règle des 0,8) ; diamètre 2,5 > 2,3, il reste dehors.
        let y = traverser(1.25);
        assert!(y < 18.0, "le prédateur ne doit pas entrer (y = {y})");
    }

    #[test]
    fn un_corps_rapide_ne_traverse_pas_un_mur() {
        let f = fourre_demo();
        let murs = f.rectangles();
        // Lancé à 50 u/s vers le mur du bas, hors du passage.
        let mut corps = CorpsPhysique::new(Vec2::new(20.0, 16.0), 1.0, 1.0);
        corps.vitesse = Vec2::new(0.0, 50.0);
        for _ in 0..30 {
            corps.integrer(1.0 / 30.0, 0.0, 4.0);
            repousser_des_obstacles(&mut corps, &murs, 0.3);
            assert!(corps.position.y <= 17.0 + 1e-4, "y = {}", corps.position.y);
        }
        assert!(corps.vitesse.y < 0.0, "le corps a rebondi");
    }

    #[test]
    fn un_corps_au_centre_d_un_mur_sort_par_le_cote_le_plus_proche() {
        let mur = Rectangle {
            min: Vec2::new(0.0, 0.0),
            max: Vec2::new(10.0, 2.0),
        };
        let mut corps = CorpsPhysique::new(Vec2::new(4.0, 1.5), 1.0, 1.0);
        mur.repousser(&mut corps, 0.3);
        assert!(
            (corps.position.y - 3.0).abs() < 1e-5,
            "{:?}",
            corps.position
        );
        assert!(!mur.touche_disque(corps.position, 1.0 - 1e-4));
    }

    #[test]
    fn les_fourres_invalides_sont_refuses() {
        let ok = fourre_demo();
        assert!(ok.problemes(0, 100.0, 100.0).is_empty());

        let hors_du_monde = Fourre {
            centre: [5.0, 50.0],
            ..ok.clone()
        };
        assert_eq!(hors_du_monde.problemes(0, 100.0, 100.0).len(), 1);

        let passage_trop_large = Fourre {
            passage: 10.0,
            ..ok.clone()
        };
        assert_eq!(passage_trop_large.problemes(0, 100.0, 100.0).len(), 1);

        let negatif = Fourre {
            epaisseur: -1.0,
            passage: 0.0,
            ..ok.clone()
        };
        assert_eq!(negatif.problemes(0, 100.0, 100.0).len(), 2);

        let infini = Fourre {
            cote: f32::INFINITY,
            ..ok.clone()
        };
        assert_eq!(infini.problemes(0, 100.0, 100.0).len(), 1);

        let voisin = Fourre {
            centre: [35.0, 25.0],
            ..ok.clone()
        };
        assert!(ok.chevauche(&voisin));
        let colle = Fourre {
            centre: [39.0, 25.0],
            ..ok.clone()
        };
        assert!(!ok.chevauche(&colle), "se toucher par un bord est permis");
    }
}
