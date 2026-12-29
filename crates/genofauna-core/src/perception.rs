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
#[cfg(target_arch = "x86_64")]
use std::sync::OnceLock;

use crate::geometrie::Vec2;

/// Niveau SIMD x86_64 mis en cache (`2` = AVX2, `1` = SSE2, `0` = scalaire)
/// pour éviter de re-tester les fonctionnalités CPU sur chaque ligne de grille.
#[cfg(target_arch = "x86_64")]
#[inline]
fn niveau_simd_x86() -> u8 {
    static NIVEAU: OnceLock<u8> = OnceLock::new();
    *NIVEAU.get_or_init(|| {
        if std::is_x86_feature_detected!("avx2") {
            2
        } else if std::is_x86_feature_detected!("sse2") {
            1
        } else {
            0
        }
    })
}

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

    /// Test géométrique ultra-rapide (sans `sqrt` ni `atan2`) indiquant si
    /// `cible` est dans la portée et le cône de l'œil. Utilisé avant tout
    /// accès mémoire secondaire (`apercus_ref`) pour éviter les cache-misses.
    #[inline]
    pub fn dans_cone_rapide(&self, cible: Vec2) -> bool {
        let dx = cible.x - self.oeil.position.x;
        let dy = cible.y - self.oeil.position.y;
        let d2 = dx * dx + dy * dy;
        if d2 > self.portee_carre {
            return false;
        }
        if d2 > 0.0 && self.cos_demi_angle > 1e-4 {
            let proj = dx * self.dir_x + dy * self.dir_y;
            if proj <= 0.0 || proj * proj < d2 * self.seuil_cos_carre {
                return false;
            }
        }
        true
    }

    /// Calcule la visibilité exacte depuis `(dx, dy, d2)` déjà connus, en
    /// coupant au plus tôt avant `atan2` grâce à une borne angulaire
    /// conservatrice (`cos(θ) ≥ 1 − θ²/2`). Résultat **strictement identique
    /// au bit près** à [`Oeil::visibilite`].
    #[inline]
    fn visibilite_exacte_depuis_ecart(&self, dx: f32, dy: f32, d2: f32, seuil: f32) -> f32 {
        let distance = d2.sqrt();
        let proximite = 1.0 - distance / self.oeil.portee;
        if proximite <= 0.0 || proximite <= seuil {
            return 0.0;
        }
        let angle = if distance > 0.0 {
            if seuil > 0.0 {
                let align_req = seuil / proximite;
                if align_req >= 1.0 {
                    return 0.0;
                }
                let theta_req = self.oeil.demi_angle * (1.0 - align_req);
                let theta_hi = theta_req + 2e-3;
                if theta_hi < std::f32::consts::FRAC_PI_2 {
                    let cos_lo = (1.0 - 0.5 * theta_hi * theta_hi).max(0.0);
                    let proj = dx * self.dir_x + dy * self.dir_y;
                    if proj < distance * cos_lo {
                        return 0.0;
                    }
                }
            }
            angle_relatif(dy.atan2(dx) - self.oeil.direction)
        } else {
            0.0
        };
        let alignement = 1.0 - angle.abs() / self.oeil.demi_angle;
        if alignement <= 0.0 {
            return 0.0;
        }
        (proximite * alignement).clamp(0.0, 1.0)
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
        meilleur.max(self.visibilite_exacte_depuis_ecart(dx, dy, d2, meilleur))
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
        self.visibilite_exacte_depuis_ecart(dx, dy, d2, seuil)
    }

    /// Évalue une tranche contiguë SoA `(xs, ys)` de granules (mode sans flore)
    /// avec filtrage vectoriel SIMD (`AVX2` par 8 ou `SSE2` par 4 sur x86_64,
    /// repli scalaire ailleurs). Résultat **strictement identique au bit près**
    /// à des appels successifs à [`Self::visibilite_si_mieux`].
    #[inline]
    pub fn meilleure_visibilite_tranche(&self, xs: &[f32], ys: &[f32], mut meilleur: f32) -> f32 {
        debug_assert_eq!(xs.len(), ys.len());
        let n = xs.len();
        if n == 0 {
            return meilleur;
        }
        #[cfg(target_arch = "x86_64")]
        {
            let niv = niveau_simd_x86();
            if n >= 8 && niv >= 2 {
                // SAFETY: AVX2 vérifié dynamiquement (mis en cache) ; les bornes de tranches sont garanties.
                return unsafe { self.meilleure_visibilite_tranche_avx2(xs, ys, meilleur) };
            }
            if n >= 4 && niv >= 1 {
                // SAFETY: SSE2 vérifié dynamiquement (mis en cache) ; les bornes de tranches sont garanties.
                return unsafe { self.meilleure_visibilite_tranche_sse2(xs, ys, meilleur) };
            }
        }
        for i in 0..n {
            meilleur = self.visibilite_si_mieux(Vec2::new(xs[i], ys[i]), meilleur);
        }
        meilleur
    }

    /// Évalue une tranche contiguë SoA `(xs, ys, especes)` de granules en mode
    /// flore (valences `DeltaNet` positives ou toxiques) avec pré-filtrage
    /// vectoriel SIMD (`AVX2` / `SSE2`). Résultat **strictement identique au bit
    /// près** à la boucle scalaire.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn meilleure_visibilite_flore_tranche(
        &self,
        xs: &[f32],
        ys: &[f32],
        especes: &[u8],
        valences: &[f32; 4],
        lire_nour: bool,
        lire_danger: bool,
        intensite_nourriture: &mut f32,
        intensite_toxine: &mut f32,
    ) {
        debug_assert_eq!(xs.len(), ys.len());
        debug_assert_eq!(xs.len(), especes.len());
        let n = xs.len();
        if n == 0 {
            return;
        }
        // Raccourci exact : quand toutes les valences sont nulles (cas fréquent
        // sur les nouvelles générations ou herbivores sans aversion active), la
        // boucle flore est mathématiquement identique au noyau sans flore.
        if valences[0] == 0.0 && valences[1] == 0.0 && valences[2] == 0.0 && valences[3] == 0.0 {
            if lire_nour {
                *intensite_nourriture =
                    self.meilleure_visibilite_tranche(xs, ys, *intensite_nourriture);
            }
            return;
        }
        #[cfg(target_arch = "x86_64")]
        {
            let niv = niveau_simd_x86();
            if n >= 8 && niv >= 2 {
                // SAFETY: AVX2 vérifié dynamiquement (mis en cache) ; les bornes de tranches sont garanties.
                unsafe {
                    self.meilleure_visibilite_flore_tranche_avx2(
                        xs,
                        ys,
                        especes,
                        valences,
                        lire_nour,
                        lire_danger,
                        intensite_nourriture,
                        intensite_toxine,
                    );
                }
                return;
            }
            if n >= 4 && niv >= 1 {
                // SAFETY: SSE2 vérifié dynamiquement (mis en cache) ; les bornes de tranches sont garanties.
                unsafe {
                    self.meilleure_visibilite_flore_tranche_sse2(
                        xs,
                        ys,
                        especes,
                        valences,
                        lire_nour,
                        lire_danger,
                        intensite_nourriture,
                        intensite_toxine,
                    );
                }
                return;
            }
        }
        for i in 0..n {
            self.accumuler_granule_flore(
                Vec2::new(xs[i], ys[i]),
                especes[i],
                valences,
                lire_nour,
                lire_danger,
                intensite_nourriture,
                intensite_toxine,
            );
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn accumuler_granule_flore(
        &self,
        pos: Vec2,
        espece: u8,
        valences: &[f32; 4],
        lire_nour: bool,
        lire_danger: bool,
        intensite_nourriture: &mut f32,
        intensite_toxine: &mut f32,
    ) {
        let v = valences[espece as usize];
        if v >= 0.0 {
            if lire_nour {
                let bonus = 1.0 + 0.5 * v;
                let vis = self.visibilite_si_mieux(pos, *intensite_nourriture / bonus);
                let eff = (vis * bonus).min(1.0);
                if eff > *intensite_nourriture {
                    *intensite_nourriture = eff;
                }
            }
        } else {
            let seuil_n = if lire_nour && (1.0 + v) > 0.0 {
                *intensite_nourriture / (1.0 + v)
            } else {
                1.0
            };
            let seuil_d = if lire_danger && (-v) > 0.0 {
                *intensite_toxine / (-v)
            } else {
                1.0
            };
            let seuil = seuil_n.min(seuil_d);
            let vis = self.visibilite_si_au_dessus(pos, seuil);
            if vis > 0.0 {
                if lire_nour {
                    let eff_n = vis * (1.0 + v).max(0.0);
                    if eff_n > *intensite_nourriture {
                        *intensite_nourriture = eff_n;
                    }
                }
                if lire_danger {
                    let eff_d = vis * (-v);
                    if eff_d > *intensite_toxine {
                        *intensite_toxine = eff_d;
                    }
                }
            }
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn meilleure_visibilite_tranche_avx2(
        &self,
        xs: &[f32],
        ys: &[f32],
        mut meilleur: f32,
    ) -> f32 {
        use std::arch::x86_64::*;

        let n = xs.len();
        let ox = _mm256_set1_ps(self.oeil.position.x);
        let oy = _mm256_set1_ps(self.oeil.position.y);
        let dx_dir = _mm256_set1_ps(self.dir_x);
        let dy_dir = _mm256_set1_ps(self.dir_y);
        let zero = _mm256_setzero_ps();
        let filtrer_cone = self.cos_demi_angle > 1e-4;
        // Légère marge conservatrice (0.999) pour ne jamais rejeter un candidat limite par arrondi.
        let seuil_cos2 = _mm256_set1_ps(self.seuil_cos_carre * 0.999);
        let mut r2_lim = {
            let r_u = if meilleur > 0.0 {
                (self.oeil.portee * (1.0 - meilleur) + 1e-3).min(self.oeil.portee)
            } else {
                self.oeil.portee
            };
            _mm256_set1_ps(r_u * r_u + 1e-3)
        };

        let mut i = 0usize;
        while i + 8 <= n {
            let vx = unsafe { _mm256_loadu_ps(xs.as_ptr().add(i)) };
            let vy = unsafe { _mm256_loadu_ps(ys.as_ptr().add(i)) };
            let dx = _mm256_sub_ps(vx, ox);
            let dy = _mm256_sub_ps(vy, oy);
            let d2 = _mm256_add_ps(_mm256_mul_ps(dx, dx), _mm256_mul_ps(dy, dy));
            let mut ok = _mm256_cmp_ps::<_CMP_LE_OQ>(d2, r2_lim);
            if filtrer_cone {
                let proj = _mm256_add_ps(_mm256_mul_ps(dx, dx_dir), _mm256_mul_ps(dy, dy_dir));
                let dev = _mm256_cmp_ps::<_CMP_GT_OQ>(proj, zero);
                let cone = _mm256_cmp_ps::<_CMP_GE_OQ>(
                    _mm256_mul_ps(proj, proj),
                    _mm256_mul_ps(d2, seuil_cos2),
                );
                let exact_zero = _mm256_cmp_ps::<_CMP_EQ_OQ>(d2, zero);
                ok = _mm256_and_ps(ok, _mm256_or_ps(exact_zero, _mm256_and_ps(dev, cone)));
            }
            let mut mask = _mm256_movemask_ps(ok) as u32;
            while mask != 0 {
                let lane = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let idx = i + lane;
                let dx = xs[idx] - self.oeil.position.x;
                let dy = ys[idx] - self.oeil.position.y;
                let d2 = dx * dx + dy * dy;
                if d2 <= self.portee_carre {
                    let avant = meilleur;
                    let vis = self.visibilite_exacte_depuis_ecart(dx, dy, d2, meilleur);
                    if vis > avant {
                        meilleur = vis;
                        let r_u =
                            (self.oeil.portee * (1.0 - meilleur) + 1e-3).min(self.oeil.portee);
                        r2_lim = _mm256_set1_ps(r_u * r_u + 1e-3);
                    }
                }
            }
            i += 8;
        }
        while i < n {
            meilleur = self.visibilite_si_mieux(Vec2::new(xs[i], ys[i]), meilleur);
            i += 1;
        }
        meilleur
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "sse2")]
    unsafe fn meilleure_visibilite_tranche_sse2(
        &self,
        xs: &[f32],
        ys: &[f32],
        mut meilleur: f32,
    ) -> f32 {
        use std::arch::x86_64::*;

        let n = xs.len();
        let ox = _mm_set1_ps(self.oeil.position.x);
        let oy = _mm_set1_ps(self.oeil.position.y);
        let dx_dir = _mm_set1_ps(self.dir_x);
        let dy_dir = _mm_set1_ps(self.dir_y);
        let zero = _mm_setzero_ps();
        let filtrer_cone = self.cos_demi_angle > 1e-4;
        let seuil_cos2 = _mm_set1_ps(self.seuil_cos_carre * 0.999);
        let mut r2_lim = {
            let r_u = if meilleur > 0.0 {
                (self.oeil.portee * (1.0 - meilleur) + 1e-3).min(self.oeil.portee)
            } else {
                self.oeil.portee
            };
            _mm_set1_ps(r_u * r_u + 1e-3)
        };

        let mut i = 0usize;
        while i + 4 <= n {
            let vx = unsafe { _mm_loadu_ps(xs.as_ptr().add(i)) };
            let vy = unsafe { _mm_loadu_ps(ys.as_ptr().add(i)) };
            let dx = _mm_sub_ps(vx, ox);
            let dy = _mm_sub_ps(vy, oy);
            let d2 = _mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy));
            let mut ok = _mm_cmple_ps(d2, r2_lim);
            if filtrer_cone {
                let proj = _mm_add_ps(_mm_mul_ps(dx, dx_dir), _mm_mul_ps(dy, dy_dir));
                let dev = _mm_cmpgt_ps(proj, zero);
                let cone = _mm_cmpge_ps(_mm_mul_ps(proj, proj), _mm_mul_ps(d2, seuil_cos2));
                let exact_zero = _mm_cmpeq_ps(d2, zero);
                ok = _mm_and_ps(ok, _mm_or_ps(exact_zero, _mm_and_ps(dev, cone)));
            }
            let mut mask = _mm_movemask_ps(ok) as u32;
            while mask != 0 {
                let lane = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let idx = i + lane;
                let dx = xs[idx] - self.oeil.position.x;
                let dy = ys[idx] - self.oeil.position.y;
                let d2 = dx * dx + dy * dy;
                if d2 <= self.portee_carre {
                    let avant = meilleur;
                    let vis = self.visibilite_exacte_depuis_ecart(dx, dy, d2, meilleur);
                    if vis > avant {
                        meilleur = vis;
                        let r_u =
                            (self.oeil.portee * (1.0 - meilleur) + 1e-3).min(self.oeil.portee);
                        r2_lim = _mm_set1_ps(r_u * r_u + 1e-3);
                    }
                }
            }
            i += 4;
        }
        while i < n {
            meilleur = self.visibilite_si_mieux(Vec2::new(xs[i], ys[i]), meilleur);
            i += 1;
        }
        meilleur
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    #[allow(clippy::too_many_arguments)]
    unsafe fn meilleure_visibilite_flore_tranche_avx2(
        &self,
        xs: &[f32],
        ys: &[f32],
        especes: &[u8],
        valences: &[f32; 4],
        lire_nour: bool,
        lire_danger: bool,
        intensite_nourriture: &mut f32,
        intensite_toxine: &mut f32,
    ) {
        use std::arch::x86_64::*;

        let n = xs.len();
        let ox = _mm256_set1_ps(self.oeil.position.x);
        let oy = _mm256_set1_ps(self.oeil.position.y);
        let dx_dir = _mm256_set1_ps(self.dir_x);
        let dy_dir = _mm256_set1_ps(self.dir_y);
        let zero = _mm256_setzero_ps();
        let filtrer_cone = self.cos_demi_angle > 1e-4;
        let seuil_cos2 = _mm256_set1_ps(self.seuil_cos_carre * 0.999);

        // Borne maximale dynamique de distance utile : se rétrécit à chaque
        // amélioration de `intensite_nourriture` / `intensite_toxine`.
        let mut max_bonus_pos = 1.0f32;
        let mut max_neg = 0.0f32;
        for &v in valences {
            if v > 0.0 {
                let b = 1.0 + 0.5 * v;
                if b > max_bonus_pos {
                    max_bonus_pos = b;
                }
            } else if -v > max_neg {
                max_neg = -v;
            }
        }
        let calcul_r2 = |in_n: f32, in_t: f32| -> f32 {
            let s_n = if lire_nour { in_n / max_bonus_pos } else { 1.0 };
            let s_t = if lire_danger && max_neg > 0.0 {
                in_t / max_neg
            } else {
                1.0
            };
            let s = s_n.min(s_t);
            let r_u = if s > 0.0 {
                (self.oeil.portee * (1.0 - s) + 1e-3).clamp(0.0, self.oeil.portee)
            } else {
                self.oeil.portee
            };
            r_u * r_u + 1e-3
        };
        let mut r2_lim = _mm256_set1_ps(calcul_r2(*intensite_nourriture, *intensite_toxine));

        let mut i = 0usize;
        while i + 8 <= n {
            let vx = unsafe { _mm256_loadu_ps(xs.as_ptr().add(i)) };
            let vy = unsafe { _mm256_loadu_ps(ys.as_ptr().add(i)) };
            let dx = _mm256_sub_ps(vx, ox);
            let dy = _mm256_sub_ps(vy, oy);
            let d2 = _mm256_add_ps(_mm256_mul_ps(dx, dx), _mm256_mul_ps(dy, dy));
            let mut ok = _mm256_cmp_ps::<_CMP_LE_OQ>(d2, r2_lim);
            if filtrer_cone {
                let proj = _mm256_add_ps(_mm256_mul_ps(dx, dx_dir), _mm256_mul_ps(dy, dy_dir));
                let dev = _mm256_cmp_ps::<_CMP_GT_OQ>(proj, zero);
                let cone = _mm256_cmp_ps::<_CMP_GE_OQ>(
                    _mm256_mul_ps(proj, proj),
                    _mm256_mul_ps(d2, seuil_cos2),
                );
                let exact_zero = _mm256_cmp_ps::<_CMP_EQ_OQ>(d2, zero);
                ok = _mm256_and_ps(ok, _mm256_or_ps(exact_zero, _mm256_and_ps(dev, cone)));
            }
            let mut mask = _mm256_movemask_ps(ok) as u32;
            while mask != 0 {
                let lane = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let idx = i + lane;
                let av_n = *intensite_nourriture;
                let av_t = *intensite_toxine;
                self.accumuler_granule_flore(
                    Vec2::new(xs[idx], ys[idx]),
                    especes[idx],
                    valences,
                    lire_nour,
                    lire_danger,
                    intensite_nourriture,
                    intensite_toxine,
                );
                if *intensite_nourriture > av_n || *intensite_toxine > av_t {
                    r2_lim = _mm256_set1_ps(calcul_r2(*intensite_nourriture, *intensite_toxine));
                }
            }
            i += 8;
        }
        while i < n {
            self.accumuler_granule_flore(
                Vec2::new(xs[i], ys[i]),
                especes[i],
                valences,
                lire_nour,
                lire_danger,
                intensite_nourriture,
                intensite_toxine,
            );
            i += 1;
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "sse2")]
    #[allow(clippy::too_many_arguments)]
    unsafe fn meilleure_visibilite_flore_tranche_sse2(
        &self,
        xs: &[f32],
        ys: &[f32],
        especes: &[u8],
        valences: &[f32; 4],
        lire_nour: bool,
        lire_danger: bool,
        intensite_nourriture: &mut f32,
        intensite_toxine: &mut f32,
    ) {
        use std::arch::x86_64::*;

        let n = xs.len();
        let ox = _mm_set1_ps(self.oeil.position.x);
        let oy = _mm_set1_ps(self.oeil.position.y);
        let dx_dir = _mm_set1_ps(self.dir_x);
        let dy_dir = _mm_set1_ps(self.dir_y);
        let zero = _mm_setzero_ps();
        let filtrer_cone = self.cos_demi_angle > 1e-4;
        let seuil_cos2 = _mm_set1_ps(self.seuil_cos_carre * 0.999);
        let r2_lim = _mm_set1_ps(self.portee_carre + 1e-3);

        let mut i = 0usize;
        while i + 4 <= n {
            let vx = unsafe { _mm_loadu_ps(xs.as_ptr().add(i)) };
            let vy = unsafe { _mm_loadu_ps(ys.as_ptr().add(i)) };
            let dx = _mm_sub_ps(vx, ox);
            let dy = _mm_sub_ps(vy, oy);
            let d2 = _mm_add_ps(_mm_mul_ps(dx, dx), _mm_mul_ps(dy, dy));
            let mut ok = _mm_cmple_ps(d2, r2_lim);
            if filtrer_cone {
                let proj = _mm_add_ps(_mm_mul_ps(dx, dx_dir), _mm_mul_ps(dy, dy_dir));
                let dev = _mm_cmpgt_ps(proj, zero);
                let cone = _mm_cmpge_ps(_mm_mul_ps(proj, proj), _mm_mul_ps(d2, seuil_cos2));
                let exact_zero = _mm_cmpeq_ps(d2, zero);
                ok = _mm_and_ps(ok, _mm_or_ps(exact_zero, _mm_and_ps(dev, cone)));
            }
            let mut mask = _mm_movemask_ps(ok) as u32;
            while mask != 0 {
                let lane = mask.trailing_zeros() as usize;
                mask &= mask - 1;
                let idx = i + lane;
                self.accumuler_granule_flore(
                    Vec2::new(xs[idx], ys[idx]),
                    especes[idx],
                    valences,
                    lire_nour,
                    lire_danger,
                    intensite_nourriture,
                    intensite_toxine,
                );
            }
            i += 4;
        }
        while i < n {
            self.accumuler_granule_flore(
                Vec2::new(xs[i], ys[i]),
                especes[i],
                valences,
                lire_nour,
                lire_danger,
                intensite_nourriture,
                intensite_toxine,
            );
            i += 1;
        }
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

    #[test]
    fn simd_tranche_et_flore_identiques_bit_a_bit_au_scalaire() {
        use crate::rng;
        use rand::RngExt;

        let mut generateur = rng::creer(17_001);
        let n = 137;
        let mut xs = Vec::with_capacity(n);
        let mut ys = Vec::with_capacity(n);
        let mut especes = Vec::with_capacity(n);
        for _ in 0..n {
            xs.push(generateur.random_range(-25.0..25.0));
            ys.push(generateur.random_range(-25.0..25.0));
            especes.push(generateur.random_range(0..4));
        }
        // Injecte un point exactement sur l'œil pour couvrir d2 == 0.
        xs[13] = 2.0;
        ys[13] = -3.0;

        let valences = [0.0, 0.75, -0.85, 0.25];
        for dir_i in 0..16 {
            let direction = dir_i as f32 * 0.41;
            let oeil_r = OeilRapide::new(Oeil {
                position: Vec2::new(2.0, -3.0),
                direction,
                portee: 18.0,
                demi_angle: 0.75,
            });
            let mut ref_simple = 0.0f32;
            for i in 0..n {
                ref_simple = oeil_r.visibilite_si_mieux(Vec2::new(xs[i], ys[i]), ref_simple);
            }
            let simd_simple = oeil_r.meilleure_visibilite_tranche(&xs, &ys, 0.0);
            assert_eq!(simd_simple.to_bits(), ref_simple.to_bits());

            let (mut ref_n, mut ref_t) = (0.0f32, 0.0f32);
            for i in 0..n {
                oeil_r.accumuler_granule_flore(
                    Vec2::new(xs[i], ys[i]),
                    especes[i],
                    &valences,
                    true,
                    true,
                    &mut ref_n,
                    &mut ref_t,
                );
            }
            let (mut simd_n, mut simd_t) = (0.0f32, 0.0f32);
            oeil_r.meilleure_visibilite_flore_tranche(
                &xs,
                &ys,
                &especes,
                &valences,
                true,
                true,
                &mut simd_n,
                &mut simd_t,
            );
            assert_eq!(simd_n.to_bits(), ref_n.to_bits());
            assert_eq!(simd_t.to_bits(), ref_t.to_bits());
        }
    }

    #[test]
    fn visibilite_coupe_angulaire_identique_bit_a_bit_a_reference() {
        use crate::rng;
        use rand::RngExt;

        let mut generateur = rng::creer(19_701);
        for dir_i in 0..12 {
            let o = Oeil {
                position: Vec2::new(3.5, -2.25),
                direction: dir_i as f32 * 0.53 - PI,
                portee: 22.0,
                demi_angle: 0.35 + (dir_i % 5) as f32 * 0.25,
            };
            let o_r = OeilRapide::new(o);
            let mut meilleur_ref = 0.0f32;
            let mut meilleur_rap = 0.0f32;
            for k in 0..1_000 {
                let c = if k == 0 {
                    o.position
                } else {
                    Vec2::new(
                        generateur.random_range(-25.0..30.0),
                        generateur.random_range(-25.0..30.0),
                    )
                };
                let v_ref = o.visibilite(c);
                let seuil = meilleur_ref;
                let v_au_dessus = o_r.visibilite_si_au_dessus(c, seuil);
                let attendu = if v_ref > seuil { v_ref } else { 0.0 };
                let obtenu = if v_au_dessus > seuil {
                    v_au_dessus
                } else {
                    0.0
                };
                assert_eq!(
                    obtenu.to_bits(),
                    attendu.to_bits(),
                    "écart bit-à-bit sur dir_i={dir_i}, k={k}, seuil={seuil}"
                );
                meilleur_ref = meilleur_ref.max(v_ref);
                meilleur_rap = o_r.visibilite_si_mieux(c, meilleur_rap);
                assert_eq!(meilleur_rap.to_bits(), meilleur_ref.to_bits());
            }
        }
    }
}
