//! Perception : ce que voient les yeux d'une créature.
//!
//! Chaque œil renvoie une intensité dans `[0, 1]` pour chaque **canal de
//! perception**. Sans prédation, un seul canal existe, la nourriture ;
//! avec la prédation (étape 5b), les trois canaux de `CANAUX` : nourriture,
//! petite créature, danger. Le nombre de canaux est donc une grandeur du
//! monde (`ConfigPredation::nombre_canaux`).
//!
//! Les entrées du cerveau sont rangées œil par œil, puis canal par canal :
//! avec `n` canaux, l'entrée de l'œil `o` pour le canal `c` porte le numéro
//! `o × n + c`. Avec un seul canal, c'est la numérotation de l'étape 3.

use std::f32::consts::{PI, TAU};

use crate::geometrie::Vec2;

/// Un canal de perception : une sorte de chose qu'un œil sait voir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Canal {
    /// Les granules.
    Nourriture,
    /// Les créatures que je pourrais mordre si j'avais une mâchoire :
    /// `rayon ≤ mon rayon × rapport_taille_max`.
    PetiteCreature,
    /// Les créatures munies d'une mâchoire qui pourraient me mordre :
    /// `mon rayon ≤ leur rayon × rapport_taille_max`.
    Danger,
    /// Les congénères de même classe écologique et leur signal/cri (étape 8b.3b).
    Allie,
}

/// Canaux de perception historiques (étape 5b) : nourriture, petite créature,
/// danger. Un monde sans prédation n'utilise que le premier ; avec `[social]`
/// (étape 8b.3b), le 4e canal (`Allie`, indice 3) s'ajoute.
pub const CANAUX: [Canal; 3] = [Canal::Nourriture, Canal::PetiteCreature, Canal::Danger];

/// Tous les canaux de perception incluant le canal allié / signal (étape 8b.3b).
pub const CANAUX_SOCIAUX: [Canal; 4] = [
    Canal::Nourriture,
    Canal::PetiteCreature,
    Canal::Danger,
    Canal::Allie,
];

/// Numéro de l'entrée du cerveau pour l'œil `oeil` et le canal `canal`,
/// dans un monde à `nombre_canaux` canaux.
pub fn numero_entree(oeil: usize, canal: usize, nombre_canaux: usize) -> usize {
    oeil * nombre_canaux + canal
}

/// Géométrie d'un œil dans le monde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oeil {
    /// Position de l'œil dans le repère du monde.
    pub position: Vec2,
    /// Direction de son axe, dans le repère du monde (radians).
    pub direction: f32,
    /// Distance de vision.
    pub portee: f32,
    /// Demi-ouverture du cône de vision (radians).
    pub demi_angle: f32,
}

impl Oeil {
    /// Visibilité d'un objet situé en `cible` :
    /// `proximite × alignement`, où
    /// - `proximite = 1 − distance / portee` (0 au-delà de la portée) ;
    /// - `alignement = 1 − |angle relatif à l'axe| / demi_angle` (0 hors du cône).
    ///
    /// Un objet exactement sur l'œil est considéré droit devant.
    pub fn visibilite(&self, cible: Vec2) -> f32 {
        let ecart = cible - self.position;
        let distance = ecart.norme();
        let proximite = 1.0 - distance / self.portee;
        if proximite <= 0.0 {
            return 0.0;
        }
        let angle = if distance > 0.0 {
            angle_relatif(ecart.y.atan2(ecart.x) - self.direction)
        } else {
            0.0
        };
        let alignement = 1.0 - angle.abs() / self.demi_angle;
        if alignement <= 0.0 {
            return 0.0;
        }
        (proximite * alignement).clamp(0.0, 1.0)
    }

    /// Intensité perçue : la **plus grande** visibilité parmi les cibles (la
    /// plus visible l'emporte ; pas de saturation par accumulation).
    pub fn intensite(&self, cibles: impl Iterator<Item = Vec2>) -> f32 {
        cibles.map(|c| self.visibilite(c)).fold(0.0, f32::max)
    }
}

/// Paramètres trigonométriques précalculés d'un œil (constants pendant toute
/// la vie de la créature) : évite les appels `sin`/`cos` redondants à chaque
/// pas de perception.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OeilPrecalcule {
    pub position: Vec2,
    pub orientation: f32,
    pub portee: f32,
    pub demi_angle: f32,
    sin_ori: f32,
    cos_ori: f32,
    sin_da: f32,
    cos_da: f32,
    seuil_cos_carre: f32,
}

impl OeilPrecalcule {
    pub fn nouveau(position: Vec2, orientation: f32, portee: f32, demi_angle: f32) -> Self {
        let (sin_ori, cos_ori) = orientation.sin_cos();
        let (sin_da, cos_da) = demi_angle.sin_cos();
        let seuil_cos = (cos_da - 1e-4).max(0.0);
        Self {
            position,
            orientation,
            portee,
            demi_angle,
            sin_ori,
            cos_ori,
            sin_da,
            cos_da,
            seuil_cos_carre: seuil_cos * seuil_cos,
        }
    }
}

/// Version précalculée d'un [`Oeil`] : boîte englobante serrée du cône de
/// vision et filtres rapides sans `sqrt` ni `atan2` (rejet hors cône et coupe
/// par la meilleure intensité déjà trouvée). Résultat identique au bit près à
/// [`Oeil::visibilite`].
#[derive(Debug, Clone, Copy)]
pub struct OeilRapide {
    pub oeil: Oeil,
    portee_carre: f32,
    dir_x: f32,
    dir_y: f32,
    cos_demi_angle: f32,
    seuil_cos_carre: f32,
    pub min: Vec2,
    pub max: Vec2,
}

impl OeilRapide {
    /// Vecteur unitaire de la direction centrale de l'œil.
    #[inline]
    pub fn direction_unitaire(&self) -> Vec2 {
        Vec2::new(self.dir_x, self.dir_y)
    }

    /// Construit un [`OeilRapide`] sans aucun appel `sin`/`cos` supplémentaire,
    /// en réutilisant `(sin_corps, cos_corps)` calculé une fois par créature.
    #[inline]
    pub fn depuis_precalcule(
        pre: &OeilPrecalcule,
        pos_corps: Vec2,
        ori_corps: f32,
        sin_corps: f32,
        cos_corps: f32,
    ) -> Self {
        Self::depuis_precalcule_echelle(pre, pos_corps, ori_corps, sin_corps, cos_corps, 1.0)
    }

    /// Comme [`Self::depuis_precalcule`], en multipliant la portée de l'œil par
    /// `facteur_portee` (cycle jour/nuit de l'étape 8b.1 ; `1.0` en plein jour).
    #[inline]
    pub fn depuis_precalcule_echelle(
        pre: &OeilPrecalcule,
        pos_corps: Vec2,
        ori_corps: f32,
        sin_corps: f32,
        cos_corps: f32,
        facteur_portee: f32,
    ) -> Self {
        let position = if pre.position.x == 0.0 && pre.position.y == 0.0 {
            pos_corps
        } else {
            Vec2::new(
                pos_corps.x + pre.position.x * cos_corps - pre.position.y * sin_corps,
                pos_corps.y + pre.position.x * sin_corps + pre.position.y * cos_corps,
            )
        };
        let direction = ori_corps + pre.orientation;
        let dir_x = cos_corps * pre.cos_ori - sin_corps * pre.sin_ori;
        let dir_y = sin_corps * pre.cos_ori + cos_corps * pre.sin_ori;
        let r = if facteur_portee == 1.0 {
            pre.portee
        } else {
            pre.portee * facteur_portee
        };

        // Deux bords du cône via identités trigonométriques (0 appel sin/cos).
        let g_x = dir_x * pre.cos_da - dir_y * pre.sin_da;
        let g_y = dir_y * pre.cos_da + dir_x * pre.sin_da;
        let d_x = dir_x * pre.cos_da + dir_y * pre.sin_da;
        let d_y = dir_y * pre.cos_da - dir_x * pre.sin_da;

        let mut min_x = position
            .x
            .min(position.x + r * g_x)
            .min(position.x + r * d_x);
        let mut max_x = position
            .x
            .max(position.x + r * g_x)
            .max(position.x + r * d_x);
        let mut min_y = position
            .y
            .min(position.y + r * g_y)
            .min(position.y + r * d_y);
        let mut max_y = position
            .y
            .max(position.y + r * g_y)
            .max(position.y + r * d_y);

        // Points cardinaux contenus dans le cône (test par produit scalaire).
        let seuil_cardinal = pre.cos_da - 1e-4;
        if dir_x >= seuil_cardinal {
            max_x = max_x.max(position.x + r);
        }
        if -dir_x >= seuil_cardinal {
            min_x = min_x.min(position.x - r);
        }
        if dir_y >= seuil_cardinal {
            max_y = max_y.max(position.y + r);
        }
        if -dir_y >= seuil_cardinal {
            min_y = min_y.min(position.y - r);
        }

        let marge = 1e-3;
        Self {
            oeil: Oeil {
                position,
                direction,
                portee: r,
                demi_angle: pre.demi_angle,
            },
            portee_carre: r * r,
            dir_x,
            dir_y,
            cos_demi_angle: pre.cos_da,
            seuil_cos_carre: pre.seuil_cos_carre,
            min: Vec2::new(min_x - marge, min_y - marge),
            max: Vec2::new(max_x + marge, max_y + marge),
        }
    }

    pub fn new(oeil: Oeil) -> Self {
        let (dir_y, dir_x) = oeil.direction.sin_cos();
        let cos_demi_angle = oeil.demi_angle.cos();
        let seuil_cos = (cos_demi_angle - 1e-4).max(0.0);
        let seuil_cos_carre = seuil_cos * seuil_cos;

        // Boîte englobante serrée du secteur circulaire : sommet + deux bords
        // + éventuels points cardinaux contenus dans le cône.
        let p = oeil.position;
        let r = oeil.portee;
        let mut min_x = p.x;
        let mut max_x = p.x;
        let mut min_y = p.y;
        let mut max_y = p.y;
        let mut inclure = |x: f32, y: f32| {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        };
        for angle in [
            oeil.direction - oeil.demi_angle,
            oeil.direction + oeil.demi_angle,
        ] {
            let (s, c) = angle.sin_cos();
            inclure(p.x + r * c, p.y + r * s);
        }
        for (angle, dx, dy) in [
            (0.0, r, 0.0),
            (std::f32::consts::FRAC_PI_2, 0.0, r),
            (PI, -r, 0.0),
            (-std::f32::consts::FRAC_PI_2, 0.0, -r),
        ] {
            if angle_relatif(angle - oeil.direction).abs() <= oeil.demi_angle + 1e-4 {
                inclure(p.x + dx, p.y + dy);
            }
        }
        let marge = 1e-3;
        Self {
            oeil,
            portee_carre: r * r,
            dir_x,
            dir_y,
            cos_demi_angle,
            seuil_cos_carre,
            min: Vec2::new(min_x - marge, min_y - marge),
            max: Vec2::new(max_x + marge, max_y + marge),
        }
    }

    /// Renvoie `meilleur.max(self.oeil.visibilite(cible))`, en sautant `sqrt`
    /// et `atan2` quand la cible est mathématiquement hors cône ou trop loin
    /// pour dépasser `meilleur`.
    #[inline]
    pub fn visibilite_si_mieux(&self, cible: Vec2, meilleur: f32) -> f32 {
        let dx = cible.x - self.oeil.position.x;
        let dy = cible.y - self.oeil.position.y;
        let d2 = dx * dx + dy * dy;
        if d2 > self.portee_carre {
            return meilleur;
        }
        if meilleur > 0.0 {
            let r_utile = self.oeil.portee * (1.0 - meilleur) + 1e-4;
            if d2 > r_utile * r_utile {
                return meilleur;
            }
        }
        if d2 > 0.0 && self.cos_demi_angle > 1e-4 {
            let proj = dx * self.dir_x + dy * self.dir_y;
            if proj <= 0.0 || proj * proj < d2 * self.seuil_cos_carre {
                return meilleur;
            }
        }
        meilleur.max(self.oeil.visibilite(cible))
    }

    /// Comme [`Self::visibilite_si_mieux`], mais renvoie `0.0` lorsque la cible
    /// est hors cône ou trop loin pour dépasser `seuil`, et la visibilité exacte
    /// `self.oeil.visibilite(cible)` sinon. Utile quand la visibilité est ensuite
    /// pondérée (camouflage, aversion toxique).
    #[inline]
    pub fn visibilite_si_au_dessus(&self, cible: Vec2, seuil: f32) -> f32 {
        let dx = cible.x - self.oeil.position.x;
        let dy = cible.y - self.oeil.position.y;
        let d2 = dx * dx + dy * dy;
        if d2 > self.portee_carre {
            return 0.0;
        }
        if seuil > 0.0 {
            if seuil >= 1.0 {
                return 0.0;
            }
            let r_utile = self.oeil.portee * (1.0 - seuil) + 1e-4;
            if d2 > r_utile * r_utile {
                return 0.0;
            }
        }
        if d2 > 0.0 && self.cos_demi_angle > 1e-4 {
            let proj = dx * self.dir_x + dy * self.dir_y;
            if proj <= 0.0 || proj * proj < d2 * self.seuil_cos_carre {
                return 0.0;
            }
        }
        self.oeil.visibilite(cible)
    }
}

/// Ramène un angle dans `[−π, π]`.
pub fn angle_relatif(angle: f32) -> f32 {
    let a = (angle + PI).rem_euclid(TAU) - PI;
    // rem_euclid peut renvoyer exactement TAU par arrondi.
    if a > PI { a - TAU } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oeil(direction: f32) -> Oeil {
        Oeil {
            position: Vec2::ZERO,
            direction,
            portee: 15.0,
            demi_angle: 0.8,
        }
    }

    #[test]
    fn angle_relatif_dans_moins_pi_pi() {
        assert!((angle_relatif(0.5) - 0.5).abs() < 1e-6);
        assert!((angle_relatif(TAU + 0.5) - 0.5).abs() < 1e-5);
        assert!((angle_relatif(-TAU - 0.5) + 0.5).abs() < 1e-5);
        assert!((angle_relatif(3.0 * PI / 2.0) + PI / 2.0).abs() < 1e-5);
    }

    #[test]
    fn une_granule_devant_a_gauche_est_mieux_vue_par_l_oeil_gauche() {
        // Créature tournée vers +x ; granule devant, un peu à gauche.
        let gauche = oeil(0.5);
        let droit = oeil(-0.5);
        let granule = Vec2::new(8.0, 4.0);
        let g = gauche.intensite([granule].into_iter());
        let d = droit.intensite([granule].into_iter());
        assert!(g > d, "gauche {g} > droit {d}");
        assert!(g > 0.0 && g <= 1.0);
    }

    #[test]
    fn derriere_ou_hors_de_portee_donne_zero() {
        let o = oeil(0.0);
        assert_eq!(
            o.intensite([Vec2::new(-5.0, 0.0)].into_iter()),
            0.0,
            "derrière"
        );
        assert_eq!(
            o.intensite([Vec2::new(16.0, 0.0)].into_iter()),
            0.0,
            "trop loin"
        );
        assert_eq!(
            // Angle atan(5/3) ≈ 1,03 rad, au-delà du demi-angle de 0,8.
            o.intensite([Vec2::new(3.0, 5.0)].into_iter()),
            0.0,
            "hors du cône"
        );
        assert_eq!(o.intensite(std::iter::empty()), 0.0, "rien à voir");
    }

    #[test]
    fn l_intensite_reste_dans_zero_un_et_la_plus_visible_l_emporte() {
        let o = oeil(0.0);
        let proche = Vec2::new(1.0, 0.0);
        let loin = Vec2::new(10.0, 0.0);
        let seule = o.intensite([proche].into_iter());
        let deux = o.intensite([proche, loin].into_iter());
        assert_eq!(seule, deux, "maximum, pas de somme");
        assert!((seule - (1.0 - 1.0 / 15.0)).abs() < 1e-6);
        assert_eq!(o.intensite([Vec2::ZERO].into_iter()), 1.0);
        for i in 0..100 {
            let angle = i as f32 * 0.1;
            let v = o.visibilite(Vec2::depuis_angle(angle) * (i as f32 * 0.2));
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn numerotation_des_entrees() {
        // Un canal : numérotation de l'étape 3.
        assert_eq!(numero_entree(0, 0, 1), 0);
        assert_eq!(numero_entree(1, 0, 1), 1);
        // Trois canaux : œil par œil, puis canal par canal.
        assert_eq!(numero_entree(0, 2, 3), 2);
        assert_eq!(numero_entree(1, 0, 3), 3);
        assert_eq!(numero_entree(1, 2, 3), 5);
    }
}
