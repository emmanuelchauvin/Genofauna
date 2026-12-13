//! Terrain 3D déterministe et hydrologie (étape 8b.1) : carte d'altitude
//! `h(x, y)` générée dans le cœur Rust à partir de la graine et du profil de
//! biome, partagée telle quelle avec Unity via la FFI.
//!
//! Règles physiques (actives uniquement si `ConfigTerrain::actif == true`) :
//! - **Eau (`h < niveau_eau`) :** bloque les créatures terrestres (rives, lacs,
//!   rivières franchissables uniquement aux gués où `h >= niveau_eau`) ;
//! - **Montagnes / falaises (`|∇h| > seuil_pente_bloquant`) :** infranchissables
//!   sauf aux cols ; sur les pentes praticables, monter coûte un frein
//!   proportionnel à la pente positive ;
//! - **Bordures d'îlot :** une bande douce le long des 4 bords garantit que les
//!   migrations et ponts cycliques restent toujours praticables ;
//! - **Végétation :** aucune plante sous l'eau ni sur les sommets rocheux, avec
//!   fertilité renforcée sur les berges et oasis.

use serde::{Deserialize, Serialize};

use crate::geometrie::Vec2;
use crate::physique::CorpsPhysique;

/// Profil géographique déterministe d'un îlot 3D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfilTerrain {
    /// Terrain plat (défaut, comportement des étapes 1 à 8a).
    #[default]
    Plat,
    /// Savane vallonnée avec un grand lac central-ouest et une crête basse à col.
    SavaneLac,
    /// Forêt coupée nord-sud par une rivière sinueuse franchissable par deux gués.
    ForetRiviere,
    /// Zone polaire barrée est-ouest par une chaîne de montagnes avec col central.
    PolaireMontagnes,
    /// Canyon aride avec mesas rocheuses autour d'une oasis centrale.
    ArideOasis,
}

/// Configuration du terrain d'un îlot (section `[terrain]` dans `ConfigMonde`).
/// Inactif par défaut (`actif = false`) : les étapes 1 à 8a restent inchangées.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigTerrain {
    pub actif: bool,
    pub profil: ProfilTerrain,
    /// Nombre de cellules par côté (`resolution + 1` sommets, défaut : 64).
    pub resolution: u32,
    /// Altitude maximale des sommets, en unités du monde (défaut : 24,0).
    pub hauteur_max: f32,
    /// Niveau de l'eau : toute altitude `< niveau_eau` est immergée (défaut : 0,0).
    pub niveau_eau: f32,
    /// Pente maximale (`|∇h|`) franchissable par une créature (défaut : 0,55).
    pub seuil_pente_bloquant: f32,
    /// Frein de propulsion en montée (`1 / (1 + cout_pente * pente_pos)`, défaut : 1,2).
    pub cout_pente: f32,
}

impl Default for ConfigTerrain {
    fn default() -> Self {
        Self {
            actif: false,
            profil: ProfilTerrain::Plat,
            resolution: 64,
            hauteur_max: 24.0,
            niveau_eau: 0.0,
            seuil_pente_bloquant: 0.55,
            cout_pente: 1.2,
        }
    }
}

/// Carte d'altitude précalculée en mémoire pour un îlot.
#[derive(Debug, Clone)]
pub struct Terrain {
    largeur: f32,
    hauteur: f32,
    resolution: usize,
    pas_x: f32,
    pas_y: f32,
    niveau_eau: f32,
    hauteur_max: f32,
    seuil_pente_bloquant: f32,
    cout_pente: f32,
    /// Grille `(resolution + 1) × (resolution + 1)` rangée par ligne `iy * (res + 1) + ix`.
    hauteurs: Vec<f32>,
}

impl Terrain {
    /// Génère le terrain de façon 100 % déterministe à partir de `graine`,
    /// des dimensions du monde et de `config`.
    pub fn generer(graine: u64, largeur: f32, hauteur: f32, config: &ConfigTerrain) -> Self {
        let res = config.resolution.clamp(8, 256) as usize;
        let cote = res + 1;
        let pas_x = largeur / res as f32;
        let pas_y = hauteur / res as f32;
        let hmax = config.hauteur_max.max(1.0);
        let mut hauteurs = vec![0.0f32; cote * cote];

        for iy in 0..cote {
            let v = iy as f32 / res as f32; // [0 ; 1] sud -> nord
            for ix in 0..cote {
                let u = ix as f32 / res as f32; // [0 ; 1] ouest -> est
                let h_brut = eval_profil(config.profil, graine, u, v, hmax);
                // Marge côtière/plaine douce sur les 6 % proches de chaque bord
                // pour que les frontières et ponts de migration restent praticables.
                let bord = u.min(1.0 - u).min(v).min(1.0 - v);
                let fondu = smoothstep(0.02, 0.08, bord);
                let h_plaine = (config.niveau_eau + 1.8).min(hmax * 0.15);
                let h = h_plaine + (h_brut - h_plaine) * fondu;
                hauteurs[iy * cote + ix] = h.clamp(-hmax * 0.35, hmax);
            }
        }

        Self {
            largeur,
            hauteur,
            resolution: res,
            pas_x,
            pas_y,
            niveau_eau: config.niveau_eau,
            hauteur_max: hmax,
            seuil_pente_bloquant: config.seuil_pente_bloquant,
            cout_pente: config.cout_pente,
            hauteurs,
        }
    }

    pub fn resolution(&self) -> u32 {
        self.resolution as u32
    }

    pub fn niveau_eau(&self) -> f32 {
        self.niveau_eau
    }

    pub fn hauteur_max(&self) -> f32 {
        self.hauteur_max
    }

    pub fn hauteurs(&self) -> &[f32] {
        &self.hauteurs
    }

    /// Altitude interpolée bilinéairement à la position `(x, y)`.
    #[inline]
    pub fn hauteur(&self, pos: Vec2) -> f32 {
        let fx = (pos.x / self.pas_x).clamp(0.0, self.resolution as f32);
        let fy = (pos.y / self.pas_y).clamp(0.0, self.resolution as f32);
        let ix = (fx.floor() as usize).min(self.resolution - 1);
        let iy = (fy.floor() as usize).min(self.resolution - 1);
        let tx = fx - ix as f32;
        let ty = fy - iy as f32;
        let cote = self.resolution + 1;
        let h00 = self.hauteurs[iy * cote + ix];
        let h10 = self.hauteurs[iy * cote + ix + 1];
        let h01 = self.hauteurs[(iy + 1) * cote + ix];
        let h11 = self.hauteurs[(iy + 1) * cote + ix + 1];
        let a = h00 + (h10 - h00) * tx;
        let b = h01 + (h11 - h01) * tx;
        a + (b - a) * ty
    }

    /// Gradient `(∂h/∂x, ∂h/∂y)` estimé localement.
    #[inline]
    pub fn pente(&self, pos: Vec2) -> Vec2 {
        let dx = self.pas_x * 0.5;
        let dy = self.pas_y * 0.5;
        let hx1 = self.hauteur(Vec2::new((pos.x + dx).min(self.largeur), pos.y));
        let hx0 = self.hauteur(Vec2::new((pos.x - dx).max(0.0), pos.y));
        let hy1 = self.hauteur(Vec2::new(pos.x, (pos.y + dy).min(self.hauteur)));
        let hy0 = self.hauteur(Vec2::new(pos.x, (pos.y - dy).max(0.0)));
        Vec2::new((hx1 - hx0) / (2.0 * dx), (hy1 - hy0) / (2.0 * dy))
    }

    /// La position est-elle dans l'eau ?
    #[inline]
    pub fn est_dans_l_eau(&self, pos: Vec2) -> bool {
        self.hauteur(pos) < self.niveau_eau
    }

    /// La position est-elle praticable par une créature terrestre ?
    /// (hors eau et pente sous le seuil de falaise).
    #[inline]
    pub fn est_praticable(&self, pos: Vec2) -> bool {
        let h = self.hauteur(pos);
        if h < self.niveau_eau {
            return false;
        }
        let g = self.pente(pos);
        g.x * g.x + g.y * g.y <= self.seuil_pente_bloquant * self.seuil_pente_bloquant
    }

    /// Une granule végétale peut-elle pousser ici ? (Jamais dans l'eau ni sur
    /// les falaises/sommets rocheux.)
    #[inline]
    pub fn granule_autorisee(&self, pos: Vec2) -> bool {
        let h = self.hauteur(pos);
        if h < self.niveau_eau + 0.15 || h > self.hauteur_max * 0.72 {
            return false;
        }
        let g = self.pente(pos);
        g.x * g.x + g.y * g.y <= self.seuil_pente_bloquant * self.seuil_pente_bloquant
    }

    /// Facteur de fertilité locale dans `[0,25 ; 1,0]` : maximal sur les berges
    /// proches de l'eau (`0,15 <= h <= 3,5`) et en plaine, plus faible en altitude.
    #[inline]
    pub fn fertilite(&self, pos: Vec2) -> f32 {
        let h = self.hauteur(pos);
        if h < self.niveau_eau + 0.15 || h > self.hauteur_max * 0.72 {
            return 0.0;
        }
        let au_dessus = h - self.niveau_eau;
        if au_dessus <= 3.5 {
            1.0
        } else {
            let ratio = ((au_dessus - 3.5) / (self.hauteur_max * 0.65)).clamp(0.0, 1.0);
            1.0 - 0.7 * ratio
        }
    }

    /// Multiplicateur de poussée selon la pente dans la direction `orientation`.
    /// En montée : freiné (`1 / (1 + cout_pente * pente_pos)`). En descente ou plat : `1.0`.
    #[inline]
    pub fn facteur_pente(&self, pos: Vec2, orientation: f32) -> f32 {
        if self.cout_pente <= 0.0 {
            return 1.0;
        }
        let g = self.pente(pos);
        let (sin_o, cos_o) = orientation.sin_cos();
        let pente_avant = g.x * cos_o + g.y * sin_o;
        if pente_avant > 0.0 {
            1.0 / (1.0 + self.cout_pente * pente_avant)
        } else {
            1.0
        }
    }

    /// Empêche un corps terrestre d'entrer dans l'eau ou dans une falaise :
    /// si la nouvelle position est impraticable, ramène le corps vers sa
    /// position précédente (ou le repousse selon le gradient de hauteur) et
    /// amortit la composante de vitesse rentrante.
    pub fn contraindre_corps(
        &self,
        corps: &mut CorpsPhysique,
        position_precedente: Vec2,
        restitution: f32,
    ) {
        if self.est_praticable(corps.position) {
            return;
        }
        let g = self.pente(corps.position);
        let h = self.hauteur(corps.position);
        // Si dans l'eau, on pousse vers la montée (+g) ; si sur une falaise, vers la descente (-g).
        let mut normale = if h < self.niveau_eau { g } else { -g };
        let len = normale.norme();
        if len > 1e-4 {
            normale = normale * (1.0 / len);
        } else {
            let retour = position_precedente - corps.position;
            let rlen = retour.norme();
            normale = if rlen > 1e-4 {
                retour * (1.0 / rlen)
            } else {
                Vec2::new(1.0, 0.0)
            };
        }

        if self.est_praticable(position_precedente) {
            corps.position = position_precedente;
        } else {
            // Petit pas vers la zone sûre.
            corps.position = Vec2::new(
                (corps.position.x + normale.x * 0.6).clamp(corps.rayon, self.largeur - corps.rayon),
                (corps.position.y + normale.y * 0.6).clamp(corps.rayon, self.hauteur - corps.rayon),
            );
        }
        let vn = corps.vitesse.x * normale.x + corps.vitesse.y * normale.y;
        if vn < 0.0 {
            let rebond = (1.0 + restitution) * vn;
            corps.vitesse.x -= rebond * normale.x;
            corps.vitesse.y -= rebond * normale.y;
        }
    }
}

// ---------------------------------------------------------------------------
// Bruit procédural déterministe & profils de biomes
// ---------------------------------------------------------------------------

fn hash_2d(graine: u64, ix: i32, iy: i32) -> f32 {
    let mut x = graine
        ^ ((ix as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        ^ ((iy as i64 as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    // Dans [0 ; 1].
    ((x >> 40) as f32) * (1.0 / ((1u64 << 24) as f32))
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bruit_valeur(graine: u64, x: f32, y: f32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let a = hash_2d(graine, ix, iy);
    let b = hash_2d(graine, ix + 1, iy);
    let c = hash_2d(graine, ix, iy + 1);
    let d = hash_2d(graine, ix + 1, iy + 1);
    let ab = a + (b - a) * sx;
    let cd = c + (d - c) * sx;
    ab + (cd - ab) * sy
}

fn fbm(graine: u64, u: f32, v: f32, freq: f32) -> f32 {
    let mut total = 0.0f32;
    let mut amp = 0.55f32;
    let mut f = freq;
    let mut norm = 0.0f32;
    for oct in 0..4u64 {
        total += amp * bruit_valeur(graine.wrapping_add(oct * 7919), u * f, v * f);
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    total / norm
}

fn eval_profil(profil: ProfilTerrain, graine: u64, u: f32, v: f32, hmax: f32) -> f32 {
    let n = fbm(graine, u, v, 4.0);
    let n_fin = fbm(graine ^ 0xA5A5_5A5A, u, v, 9.0);
    match profil {
        ProfilTerrain::Plat => 1.0,
        ProfilTerrain::SavaneLac => {
            // Collines douces + grand lac central-ouest + petite crête rocheuse à l'est.
            let collines = 1.2 + (n * 0.75 + n_fin * 0.25) * (hmax * 0.30);
            let dx = (u - 0.38) * 1.15;
            let dy = (v - 0.52) * 1.0;
            let dist_lac = (dx * dx + dy * dy).sqrt();
            let cuvette = (1.0 - smoothstep(0.08, 0.22, dist_lac)) * (hmax * 0.42);
            // Crête rocheuse au nord-est avec large passage.
            let dr = ((u - 0.74) / 0.14).powi(2) + ((v - 0.72) / 0.10).powi(2);
            let crete = (-dr).exp() * (hmax * 0.55);
            collines + crete - cuvette
        }
        ProfilTerrain::ForetRiviere => {
            // Vallée boisée coupée nord-sud par une rivière sinueuse + deux gués.
            let base = 1.6 + (n * 0.7 + n_fin * 0.3) * (hmax * 0.34);
            let centre_riviere = 0.50 + 0.09 * (v * std::f32::consts::TAU * 1.2).sin();
            let dist_riv = (u - centre_riviere).abs();
            // Deux gués naturels à v = 0,28 et v = 0,72 (coupent la profondeur).
            let gue1 = (-((v - 0.28) / 0.06).powi(2)).exp();
            let gue2 = (-((v - 0.72) / 0.06).powi(2)).exp();
            let facteur_gue = (1.0 - 0.88 * gue1.max(gue2)).clamp(0.12, 1.0);
            let lit = (1.0 - smoothstep(0.025, 0.085, dist_riv)) * (hmax * 0.40) * facteur_gue;
            // Petits reliefs boisés sur les flancs.
            let flancs = smoothstep(0.15, 0.42, dist_riv) * (hmax * 0.22) * n;
            base + flancs - lit
        }
        ProfilTerrain::PolaireMontagnes => {
            // Chaîne alpine est-ouest avec un col central franchissable + pente nord.
            let base = 1.4 + (n * 0.65 + n_fin * 0.35) * (hmax * 0.24) + v * (hmax * 0.14);
            let dist_chaine = (v - 0.52 - 0.05 * (u * std::f32::consts::PI * 2.0).sin()).abs();
            // Col central autour de u = 0,50 (largeur confortable).
            let col = (-((u - 0.50) / 0.11).powi(2)).exp();
            let crete = (1.0 - smoothstep(0.03, 0.19, dist_chaine))
                * (1.0 - 0.85 * col)
                * (hmax * 0.82)
                * (0.75 + 0.35 * n_fin);
            // Petit lac glaciaire au sud-ouest.
            let dl = ((u - 0.26) / 0.11).powi(2) + ((v - 0.25) / 0.09).powi(2);
            let lac = (-dl).exp() * (hmax * 0.32);
            base + crete - lac
        }
        ProfilTerrain::ArideOasis => {
            // Mesas rocheuses périphériques entourant une oasis centrale (plan d'eau).
            let base = 1.5 + (n * 0.7 + n_fin * 0.3) * (hmax * 0.28);
            let dx = u - 0.50;
            let dy = v - 0.50;
            let dist_centre = (dx * dx + dy * dy).sqrt();
            // Oasis (petit bassin d'eau au centre + berge fertile).
            let bassin = (1.0 - smoothstep(0.05, 0.14, dist_centre)) * (hmax * 0.38);
            // Deux mesas à l'ouest et à l'est (laissant des canyons nord/sud/centre).
            let m1 = (-(((u - 0.22) / 0.11).powi(2) + ((v - 0.64) / 0.16).powi(2))).exp();
            let m2 = (-(((u - 0.78) / 0.12).powi(2) + ((v - 0.36) / 0.16).powi(2))).exp();
            let mesas = (m1 + m2).min(1.0) * (hmax * 0.68);
            base + mesas - bassin
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_quatre_profils_sont_deterministes_ont_eau_et_relief_et_bords_praticables() {
        for (graine, profil) in [
            (1, ProfilTerrain::SavaneLac),
            (2, ProfilTerrain::ForetRiviere),
            (3, ProfilTerrain::PolaireMontagnes),
            (4, ProfilTerrain::ArideOasis),
        ] {
            let cfg = ConfigTerrain {
                actif: true,
                profil,
                ..ConfigTerrain::default()
            };
            let t1 = Terrain::generer(graine, 400.0, 400.0, &cfg);
            let t2 = Terrain::generer(graine, 400.0, 400.0, &cfg);
            assert_eq!(t1.hauteurs(), t2.hauteurs(), "déterministe");

            let a_eau = t1.hauteurs().iter().any(|&h| h < t1.niveau_eau());
            let max_h = t1
                .hauteurs()
                .iter()
                .copied()
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(a_eau, "{profil:?} doit contenir au moins un point d'eau");
            assert!(max_h > 6.0, "{profil:?} doit avoir du relief (max={max_h})");

            // Les 4 milieux de bords doivent rester praticables pour les migrations.
            for pos in [
                Vec2::new(200.0, 4.0),
                Vec2::new(200.0, 396.0),
                Vec2::new(4.0, 200.0),
                Vec2::new(396.0, 200.0),
            ] {
                assert!(
                    t1.est_praticable(pos),
                    "{profil:?} bord {pos:?} doit être praticable (h={})",
                    t1.hauteur(pos)
                );
            }
        }
    }

    #[test]
    fn la_riviere_possede_bien_des_gues_praticables() {
        let cfg = ConfigTerrain {
            actif: true,
            profil: ProfilTerrain::ForetRiviere,
            ..ConfigTerrain::default()
        };
        let t = Terrain::generer(2, 400.0, 400.0, &cfg);
        // Gué autour de v = 0,28 (y = 112) et v = 0,72 (y = 288) : toute la ligne x doit être sèche.
        let mut secs_gue1 = 0;
        let mut mouilles_milieu = 0;
        for i in 10..390 {
            if !t.est_dans_l_eau(Vec2::new(i as f32, 112.0)) {
                secs_gue1 += 1;
            }
            if t.est_dans_l_eau(Vec2::new(i as f32, 200.0)) {
                mouilles_milieu += 1;
            }
        }
        assert_eq!(
            secs_gue1, 380,
            "le gué à y=112 doit traverser la rivière à sec"
        );
        assert!(
            mouilles_milieu > 15,
            "la rivière au milieu (y=200) doit contenir de l'eau"
        );
    }

    #[test]
    fn le_col_polaire_laisse_passer_entre_deux_sommets() {
        let cfg = ConfigTerrain {
            actif: true,
            profil: ProfilTerrain::PolaireMontagnes,
            ..ConfigTerrain::default()
        };
        let t = Terrain::generer(3, 400.0, 400.0, &cfg);
        let h_col = t.hauteur(Vec2::new(200.0, 208.0));
        let h_pic_est = t.hauteur(Vec2::new(300.0, 208.0));
        assert!(
            h_pic_est > h_col + 6.0,
            "les pics ({h_pic_est:.1}) doivent dominer le col central ({h_col:.1})"
        );
        assert!(t.est_praticable(Vec2::new(200.0, 208.0)));
    }
}
