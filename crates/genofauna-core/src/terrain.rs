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
    /// Océan équatorial parsemé d'îles volcaniques et d'un atoll corallien (étape 9b).
    OceanArchipel,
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
    /// Regroupement de la végétation en patchs fertiles (berges, enclaves, oasis,
    /// clairières) dans `[0 ; 1]` : `0` = uniforme selon l'altitude, `0,8` = patchs
    /// nets séparés par de grandes plaines clairsemées (défaut : 0,0).
    pub patchs_nourriture: f32,
    /// Active la vie aquatique & amphibie (étape 8b.3c : gène `aquatique ∈ [0 ; 1]`,
    /// algues dans les lacs/rivières/oasis, nageoires et compromis terre/eau).
    /// Faux par défaut → empreintes 1–8b.3b strictement inchangées.
    pub vie_aquatique: bool,
    /// Fertilité des algues / phytoplancton dans l'eau (`[0 ; 1]`, défaut : `0,85`).
    pub fertilite_aquatique: f32,
    /// Seuil en-dessous duquel une créature est purement terrestre (bloquée par l'eau).
    pub seuil_terrestre: f32,
    /// Seuil au-dessus duquel une créature est purement aquatique (bloquée sur terre).
    pub seuil_aquatique: f32,
    /// Probabilité de muter le gène `aquatique` à la reproduction.
    pub proba_perturber_aquatique: f32,
    /// Écart-type gaussien de la mutation du gène `aquatique`.
    pub ecart_type_aquatique: f32,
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
            patchs_nourriture: 0.0,
            vie_aquatique: false,
            fertilite_aquatique: 0.85,
            seuil_terrestre: 0.25,
            seuil_aquatique: 0.75,
            proba_perturber_aquatique: 0.12,
            ecart_type_aquatique: 0.12,
        }
    }
}

/// Carte d'altitude et de fertilité précalculée en mémoire pour un îlot.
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
    vie_aquatique: bool,
    fertilite_aquatique: f32,
    seuil_terrestre: f32,
    seuil_aquatique: f32,
    /// Grille `(resolution + 1) × (resolution + 1)` rangée par ligne `iy * (res + 1) + ix`.
    hauteurs: Vec<f32>,
    /// Carte de fertilité végétale précalculée dans `[0 ; 1]` sur la même grille.
    fertilites: Vec<f32>,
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
        let patchs = config.patchs_nourriture.clamp(0.0, 1.0);
        let mut hauteurs = vec![0.0f32; cote * cote];
        let mut fertilites = vec![0.0f32; cote * cote];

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
                let h = (h_plaine + (h_brut - h_plaine) * fondu).clamp(-hmax * 0.35, hmax);
                hauteurs[iy * cote + ix] = h;
                fertilites[iy * cote + ix] = eval_fertilite(
                    config.profil,
                    graine,
                    u,
                    v,
                    h,
                    config.niveau_eau,
                    hmax,
                    patchs,
                );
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
            vie_aquatique: config.vie_aquatique,
            fertilite_aquatique: config.fertilite_aquatique.clamp(0.0, 1.0),
            seuil_terrestre: config.seuil_terrestre.clamp(0.0, 0.5),
            seuil_aquatique: config.seuil_aquatique.clamp(0.5, 1.0),
            hauteurs,
            fertilites,
        }
    }

    pub fn vie_aquatique(&self) -> bool {
        self.vie_aquatique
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

    pub fn fertilites(&self) -> &[f32] {
        &self.fertilites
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
    /// (hors eau ; la limite de pente de falaise ne s'applique qu'au-dessus de la
    /// berge `niveau_eau + 2,5` afin d'éviter tout piège oscillant eau ↔ pente
    /// raide sur les rives des lacs et rivières).
    #[inline]
    pub fn est_praticable(&self, pos: Vec2) -> bool {
        let h = self.hauteur(pos);
        if h < self.niveau_eau {
            return false;
        }
        if h < self.niveau_eau + 2.5 {
            return true;
        }
        let g = self.pente(pos);
        g.x * g.x + g.y * g.y <= self.seuil_pente_bloquant * self.seuil_pente_bloquant
    }

    /// La position est-elle praticable par une créature dotée du gène
    /// `aquatique ∈ [0 ; 1]` (étape 8b.3c) ?
    /// - `< seuil_terrestre` (`0,25`) : terrestre pur (bloqué par l'eau + falaises).
    /// - `[seuil_terrestre ; seuil_aquatique]` : amphibie (libre terre & eau, bloqué uniquement par falaises).
    /// - `> seuil_aquatique` (`0,75`) : aquatique pur (uniquement dans l'eau).
    #[inline]
    pub fn est_praticable_pour(&self, pos: Vec2, aquatique: f32) -> bool {
        if !self.vie_aquatique || aquatique < self.seuil_terrestre {
            return self.est_praticable(pos);
        }
        let h = self.hauteur(pos);
        if aquatique > self.seuil_aquatique {
            return h < self.niveau_eau;
        }
        // Amphibie : libre dans l'eau et sur les berges, bloqué par les falaises.
        if h < self.niveau_eau + 2.5 {
            return true;
        }
        let g = self.pente(pos);
        g.x * g.x + g.y * g.y <= self.seuil_pente_bloquant * self.seuil_pente_bloquant
    }

    /// Une granule végétale peut-elle pousser ici ? (Jamais sur les falaises/sommets
    /// rocheux ; dans l'eau uniquement lorsque `vie_aquatique` est actif → algues.)
    #[inline]
    pub fn granule_autorisee(&self, pos: Vec2) -> bool {
        let h = self.hauteur(pos);
        if h < self.niveau_eau + 0.15 {
            return self.vie_aquatique
                && self.fertilite_aquatique > 0.0
                && h < self.niveau_eau - 0.10;
        }
        if h > self.hauteur_max * 0.72 {
            return false;
        }
        let g = self.pente(pos);
        g.x * g.x + g.y * g.y <= self.seuil_pente_bloquant * self.seuil_pente_bloquant
    }

    /// Facteur de fertilité locale dans `[0,0 ; 1,0]` (interpolé depuis la
    /// carte de fertilité précalculée : berges, enclaves, oasis, bosquets, et
    /// algues dans l'eau si `vie_aquatique` est actif).
    #[inline]
    pub fn fertilite(&self, pos: Vec2) -> f32 {
        let h = self.hauteur(pos);
        if h < self.niveau_eau + 0.15 {
            if self.vie_aquatique && h < self.niveau_eau - 0.10 {
                return self.fertilite_aquatique;
            }
            return 0.0;
        }
        if h > self.hauteur_max * 0.72 {
            return 0.0;
        }
        let fx = (pos.x / self.pas_x).clamp(0.0, self.resolution as f32);
        let fy = (pos.y / self.pas_y).clamp(0.0, self.resolution as f32);
        let ix = (fx.floor() as usize).min(self.resolution - 1);
        let iy = (fy.floor() as usize).min(self.resolution - 1);
        let tx = fx - ix as f32;
        let ty = fy - iy as f32;
        let cote = self.resolution + 1;
        let f00 = self.fertilites[iy * cote + ix];
        let f10 = self.fertilites[iy * cote + ix + 1];
        let f01 = self.fertilites[(iy + 1) * cote + ix];
        let f11 = self.fertilites[(iy + 1) * cote + ix + 1];
        let a = f00 + (f10 - f00) * tx;
        let b = f01 + (f11 - f01) * tx;
        (a + (b - a) * ty).clamp(0.0, 1.0)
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

    /// Multiplicateur de poussée selon le milieu (terre vs eau), la pente et
    /// le gène `aquatique ∈ [0 ; 1]` (étape 8b.3c).
    /// - Terrestre (`0`) : `1,00` sur terre (avec pente), interdit en eau.
    /// - Amphibie (`0,5`) : `~0,72` sur terre, `~0,78` dans l'eau (sans pente).
    /// - Aquatique (`1,0`) : `1,20` dans l'eau (hydrodynamique, sans pente), interdit sur terre.
    #[inline]
    pub fn facteur_propulsion(&self, pos: Vec2, orientation: f32, aquatique: f32) -> f32 {
        if !self.vie_aquatique {
            return self.facteur_pente(pos, orientation);
        }
        let aq = aquatique.clamp(0.0, 1.0);
        if self.hauteur(pos) < self.niveau_eau {
            // Dans l'eau : zéro pente, poussée croissante avec `aquatique` (`0,35` → `1,20`).
            (0.35 + 0.85 * aq).clamp(0.25, 1.25)
        } else {
            // Sur terre : poussée décroissante avec `aquatique` (`1,00` → `0,45`) × pente.
            let mult_terre = (1.0 - 0.55 * aq).max(0.35);
            mult_terre * self.facteur_pente(pos, orientation)
        }
    }

    /// Empêche un corps de sortir de son milieu praticable (terrestre, amphibie
    /// ou aquatique pur) : glissement tangentiel doux le long de la rive ou de
    /// la falaise, sans rebond tressautant.
    pub fn contraindre_corps_pour(
        &self,
        corps: &mut CorpsPhysique,
        position_precedente: Vec2,
        restitution: f32,
        aquatique: f32,
    ) {
        if !self.vie_aquatique || aquatique < self.seuil_terrestre {
            self.contraindre_corps(corps, position_precedente, restitution);
            return;
        }
        if self.est_praticable_pour(corps.position, aquatique) {
            return;
        }
        let g = self.pente(corps.position);
        // Pour un aquatique pur sorti de l'eau (`h >= niveau_eau`) ou un amphibie
        // sur une falaise, la normale vers la zone praticable pointe vers la descente (`-g`).
        let mut normale = -g;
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
        let deplacement = corps.position - position_precedente;
        let dn = deplacement.x * normale.x + deplacement.y * normale.y;
        let glisse = if dn < 0.0 {
            Vec2::new(
                (position_precedente.x + deplacement.x - dn * normale.x)
                    .clamp(corps.rayon, self.largeur - corps.rayon),
                (position_precedente.y + deplacement.y - dn * normale.y)
                    .clamp(corps.rayon, self.hauteur - corps.rayon),
            )
        } else {
            position_precedente
        };
        if self.est_praticable_pour(glisse, aquatique) {
            corps.position = glisse;
        } else if self.est_praticable_pour(position_precedente, aquatique) {
            corps.position = position_precedente;
        } else {
            corps.position = Vec2::new(
                (corps.position.x + normale.x * 0.25)
                    .clamp(corps.rayon, self.largeur - corps.rayon),
                (corps.position.y + normale.y * 0.25)
                    .clamp(corps.rayon, self.hauteur - corps.rayon),
            );
        }
        let vn = corps.vitesse.x * normale.x + corps.vitesse.y * normale.y;
        if vn < 0.0 {
            corps.vitesse.x -= vn * normale.x;
            corps.vitesse.y -= vn * normale.y;
        }
        let (sin_o, cos_o) = corps.orientation.sin_cos();
        let face = cos_o * normale.x + sin_o * normale.y;
        if face < 0.15 {
            let croix = cos_o * normale.y - sin_o * normale.x;
            let signe = if croix >= 0.0 { 1.0 } else { -1.0 };
            corps.orientation =
                (corps.orientation + signe * 0.15).rem_euclid(std::f32::consts::TAU);
        }
    }

    /// Empêche un corps terrestre d'entrer dans l'eau ou dans une falaise :
    /// ramène doucement le corps sur la berge praticable, fait glisser sa vitesse
    /// le long de la rive (sans rebond tressautant) et dévie légèrement son cap
    /// vers la tangente lorsqu'il fonce de face dans l'obstacle.
    pub fn contraindre_corps(
        &self,
        corps: &mut CorpsPhysique,
        position_precedente: Vec2,
        _restitution: f32,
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

        // Glissement tangentiel propre le long de la rive si possible, sinon retour doux.
        let deplacement = corps.position - position_precedente;
        let dn = deplacement.x * normale.x + deplacement.y * normale.y;
        let glisse = if dn < 0.0 {
            Vec2::new(
                (position_precedente.x + deplacement.x - dn * normale.x)
                    .clamp(corps.rayon, self.largeur - corps.rayon),
                (position_precedente.y + deplacement.y - dn * normale.y)
                    .clamp(corps.rayon, self.hauteur - corps.rayon),
            )
        } else {
            position_precedente
        };

        if self.est_praticable(glisse) {
            corps.position = glisse;
        } else if self.est_praticable(position_precedente) {
            corps.position = position_precedente;
        } else {
            // Repousse progressivement hors de l'eau (sans grand saut oscillant).
            corps.position = Vec2::new(
                (corps.position.x + normale.x * 0.25)
                    .clamp(corps.rayon, self.largeur - corps.rayon),
                (corps.position.y + normale.y * 0.25)
                    .clamp(corps.rayon, self.hauteur - corps.rayon),
            );
        }

        // Annule uniquement la composante rentrante (glissement fluide, zéro tressautement).
        let vn = corps.vitesse.x * normale.x + corps.vitesse.y * normale.y;
        if vn < 0.0 {
            corps.vitesse.x -= vn * normale.x;
            corps.vitesse.y -= vn * normale.y;
        }

        // Si le cap pointe vers la rive/falaise, dévie doucement vers la tangente
        // côté terre ferme pour contourner naturellement lacs et falaises.
        let (sin_o, cos_o) = corps.orientation.sin_cos();
        let face = cos_o * normale.x + sin_o * normale.y;
        if face < 0.15 {
            let croix = cos_o * normale.y - sin_o * normale.x;
            let signe = if croix >= 0.0 { 1.0 } else { -1.0 };
            corps.orientation =
                (corps.orientation + signe * 0.15).rem_euclid(std::f32::consts::TAU);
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

/// Enclave naturelle en couronne rocheuse autour de `centre` percée de
/// deux passages orientés aux angles `angles` (en radians).
fn anneau_enclave(
    u: f32,
    v: f32,
    centre: (f32, f32),
    r_centre: f32,
    epaisseur: f32,
    angles: (f32, f32),
) -> f32 {
    let dx = u - centre.0;
    let dy = v - centre.1;
    let r = (dx * dx + dy * dy).sqrt();
    let profil_r = (-((r - r_centre) / epaisseur).powi(2)).exp();
    if profil_r < 0.01 {
        return 0.0;
    }
    let ang = dy.atan2(dx);
    let d1 = (ang - angles.0).sin().atan2((ang - angles.0).cos()).abs();
    let d2 = (ang - angles.1).sin().atan2((ang - angles.1).cos()).abs();
    let ouverture = smoothstep(0.22, 0.52, d1) * smoothstep(0.22, 0.52, d2);
    profil_r * ouverture
}

fn eval_profil(profil: ProfilTerrain, graine: u64, u: f32, v: f32, hmax: f32) -> f32 {
    let n = fbm(graine, u, v, 4.0);
    let n_fin = fbm(graine ^ 0xA5A5_5A5A, u, v, 9.0);
    match profil {
        ProfilTerrain::Plat => 1.0,
        ProfilTerrain::SavaneLac => {
            // Collines douces + grand lac ouest abritant une ÎLE-ENCLAVE reliée
            // par un isthme étroit à l'est + crique-enclave au nord-est.
            let collines = 1.4 + (n * 0.75 + n_fin * 0.25) * (hmax * 0.24);
            let dx = u - 0.35;
            let dy = v - 0.50;
            let dist_lac = (dx * dx + dy * dy).sqrt();
            let cuvette = (1.0 - smoothstep(0.14, 0.24, dist_lac)) * (hmax * 0.44);
            // Île-enclave fertile au cœur du lac (diamètre ~70 unités).
            let ile = (1.0 - smoothstep(0.055, 0.105, dist_lac)) * (hmax * 0.42);
            // Isthme étroit reliant l'île à la rive est (v ≈ 0,50, u ∈ [0,40 ; 0,60]).
            let isthme_y = (-((v - 0.50) / 0.026).powi(2)).exp();
            let isthme_x = smoothstep(0.37, 0.43, u) * (1.0 - smoothstep(0.54, 0.61, u));
            let isthme = isthme_x * isthme_y * (hmax * 0.36);
            // Enclave en fer à cheval au nord-est (ouverte vers le sud-ouest).
            let crique = anneau_enclave(u, v, (0.78, 0.75), 0.125, 0.032, (-2.35, -2.35))
                * (hmax * 0.56)
                * (0.80 + 0.30 * n_fin);
            collines + ile + isthme + crique - cuvette
        }
        ProfilTerrain::ForetRiviere => {
            // Vallée boisée coupée nord-sud par une rivière sinueuse à deux gués,
            // encadrée par DEUX CLAIRIÈRES-ENCLAVES naturelles (remplacent les 4 boîtes).
            let base = 1.6 + (n * 0.7 + n_fin * 0.3) * (hmax * 0.24);
            let centre_riviere = 0.50 + 0.075 * (v * std::f32::consts::TAU * 1.15).sin();
            let dist_riv = (u - centre_riviere).abs();
            // Deux gués naturels à v = 0,28 et v = 0,72.
            let gue1 = (-((v - 0.28) / 0.06).powi(2)).exp();
            let gue2 = (-((v - 0.72) / 0.06).powi(2)).exp();
            let facteur_gue = (1.0 - 0.88 * gue1.max(gue2)).clamp(0.12, 1.0);
            let lit = (1.0 - smoothstep(0.024, 0.080, dist_riv)) * (hmax * 0.42) * facteur_gue;
            // Enclave Ouest (u=0,22, v=0,32) ouverte vers le gué sud (Est) et le Nord.
            let enc_o = anneau_enclave(u, v, (0.22, 0.32), 0.125, 0.028, (0.0, 1.55))
                * (hmax * 0.60)
                * (0.85 + 0.25 * n_fin);
            // Enclave Est (u=0,78, v=0,68) ouverte vers le gué nord (Ouest) et le Sud.
            let enc_e = anneau_enclave(
                u,
                v,
                (0.78, 0.68),
                0.125,
                0.028,
                (std::f32::consts::PI, -1.55),
            ) * (hmax * 0.60)
                * (0.85 + 0.25 * n_fin);
            base + enc_o + enc_e - lit
        }
        ProfilTerrain::PolaireMontagnes => {
            // Chaîne alpine est-ouest avec col central + lac glaciaire sud-ouest
            // + cirque alpin abrité au nord-est.
            let base = 1.4 + (n * 0.65 + n_fin * 0.35) * (hmax * 0.20) + v * (hmax * 0.12);
            let dist_chaine = (v - 0.52 - 0.05 * (u * std::f32::consts::PI * 2.0).sin()).abs();
            let col = (-((u - 0.50) / 0.11).powi(2)).exp();
            let crete = (1.0 - smoothstep(0.03, 0.18, dist_chaine))
                * (1.0 - 0.85 * col)
                * (hmax * 0.82)
                * (0.78 + 0.30 * n_fin);
            let dl = ((u - 0.26) / 0.11).powi(2) + ((v - 0.24) / 0.09).powi(2);
            let lac = (-dl).exp() * (hmax * 0.34);
            // Cirque nord-est abrité, ouvert vers l'ouest (vers le col).
            let cirque = anneau_enclave(
                u,
                v,
                (0.79, 0.78),
                0.115,
                0.030,
                (std::f32::consts::PI, -2.5),
            ) * (hmax * 0.55)
                * (0.85 + 0.25 * n_fin);
            base + crete + cirque - lac
        }
        ProfilTerrain::ArideOasis => {
            // Oasis centrale fertile entourée de mesas et de deux canyons-enclaves.
            let base = 1.5 + (n * 0.7 + n_fin * 0.3) * (hmax * 0.22);
            let dx = u - 0.50;
            let dy = v - 0.50;
            let dist_centre = (dx * dx + dy * dy).sqrt();
            let bassin = (1.0 - smoothstep(0.05, 0.135, dist_centre)) * (hmax * 0.40);
            let m1 = (-(((u - 0.22) / 0.11).powi(2) + ((v - 0.68) / 0.14).powi(2))).exp();
            let m2 = (-(((u - 0.78) / 0.11).powi(2) + ((v - 0.32) / 0.14).powi(2))).exp();
            let mesas = (m1 + m2).min(1.0) * (hmax * 0.72);
            // Deux cirques-canyons enclavés au sud-ouest et au nord-est.
            let c1 = anneau_enclave(u, v, (0.22, 0.26), 0.115, 0.028, (0.75, 0.75)) * (hmax * 0.56);
            let c2 =
                anneau_enclave(u, v, (0.78, 0.74), 0.115, 0.028, (-2.35, -2.35)) * (hmax * 0.56);
            base + mesas + c1 + c2 - bassin
        }
        ProfilTerrain::OceanArchipel => {
            // Vaste océan profond parsemé d'une île volcanique centrale à caldeira,
            // deux îles tropicales et un atoll corallien (étape 9b).
            let fond_marin = -hmax * 0.24 + (n * 0.65 + n_fin * 0.35) * (hmax * 0.12);
            // Île volcanique centrale (u=0,50, v=0,50) avec cratère fertile.
            let d_volc = ((u - 0.50).powi(2) + (v - 0.50).powi(2)).sqrt();
            let ile_centrale = (1.0 - smoothstep(0.08, 0.19, d_volc)) * (hmax * 0.66);
            let caldeira = (1.0 - smoothstep(0.02, 0.06, d_volc)) * (hmax * 0.36);
            // Île tropicale sud-ouest (u=0,25, v=0,30).
            let d_so = ((u - 0.25).powi(2) + (v - 0.30).powi(2)).sqrt();
            let ile_so = (1.0 - smoothstep(0.05, 0.14, d_so)) * (hmax * 0.44);
            // Île tropicale nord-est (u=0,75, v=0,70).
            let d_ne = ((u - 0.75).powi(2) + (v - 0.70).powi(2)).sqrt();
            let ile_ne = (1.0 - smoothstep(0.05, 0.14, d_ne)) * (hmax * 0.44);
            // Atoll corallien annulaire au sud-est (u=0,74, v=0,27).
            let atoll =
                anneau_enclave(u, v, (0.74, 0.27), 0.095, 0.026, (2.4, -0.7)) * (hmax * 0.38);
            fond_marin + ile_centrale - caldeira + ile_so + ile_ne + atoll
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn eval_fertilite(
    profil: ProfilTerrain,
    graine: u64,
    u: f32,
    v: f32,
    h: f32,
    niveau_eau: f32,
    hmax: f32,
    patchs: f32,
) -> f32 {
    if h < niveau_eau + 0.15 || h > hmax * 0.72 {
        return 0.0;
    }
    let au_dessus = h - niveau_eau;
    let fert_altitude = if au_dessus <= 3.5 {
        1.0
    } else {
        let ratio = ((au_dessus - 3.5) / (hmax * 0.65)).clamp(0.0, 1.0);
        1.0 - 0.7 * ratio
    };
    if patchs <= 0.0 {
        return fert_altitude;
    }

    // Petits bosquets secondaires (plus rares) + berges et enclaves très fertiles
    // pour former de vrais aimants à troupeaux dans les 4 biomes (comme l'oasis).
    let n_patch = fbm(graine ^ 0x51C3_91B7, u, v, 5.2);
    let bosquet = smoothstep(0.56, 0.74, n_patch);
    // Berges proches de l'eau (très fertiles : anneaux autour des lacs, rivière et oasis).
    let berge = 1.0 - smoothstep(0.25, 4.2, au_dessus);

    // Bonus fort au cœur des enclaves naturelles, rives et oasis de chaque biome.
    let coeur_enclave = match profil {
        ProfilTerrain::Plat => 0.0,
        ProfilTerrain::SavaneLac => {
            let d_lac = ((u - 0.35).powi(2) + (v - 0.50).powi(2)).sqrt();
            let d_criq = ((u - 0.78).powi(2) + (v - 0.75).powi(2)).sqrt();
            let ile = 1.0 - smoothstep(0.06, 0.11, d_lac);
            let rive_lac = smoothstep(0.18, 0.23, d_lac) * (1.0 - smoothstep(0.27, 0.34, d_lac));
            let crique = 1.0 - smoothstep(0.07, 0.13, d_criq);
            ile.max(rive_lac * 0.95).max(crique)
        }
        ProfilTerrain::ForetRiviere => {
            let d1 = ((u - 0.22).powi(2) + (v - 0.32).powi(2)).sqrt();
            let d2 = ((u - 0.78).powi(2) + (v - 0.68).powi(2)).sqrt();
            (1.0 - smoothstep(0.07, 0.13, d1)).max(1.0 - smoothstep(0.07, 0.13, d2))
        }
        ProfilTerrain::PolaireMontagnes => {
            let d_cirq = ((u - 0.79).powi(2) + (v - 0.78).powi(2)).sqrt();
            let d_lac = ((u - 0.26).powi(2) + (v - 0.24).powi(2)).sqrt();
            let d_col = ((u - 0.50).powi(2) + (v - 0.44).powi(2)).sqrt();
            (1.0 - smoothstep(0.06, 0.12, d_cirq))
                .max(1.0 - smoothstep(0.10, 0.21, d_lac))
                .max((1.0 - smoothstep(0.06, 0.14, d_col)) * 0.85)
        }
        ProfilTerrain::ArideOasis => {
            let d_oasis = ((u - 0.50).powi(2) + (v - 0.50).powi(2)).sqrt();
            let d_c1 = ((u - 0.22).powi(2) + (v - 0.26).powi(2)).sqrt();
            let d_c2 = ((u - 0.78).powi(2) + (v - 0.74).powi(2)).sqrt();
            let oasis = 1.0 - smoothstep(0.11, 0.24, d_oasis);
            let canyons =
                (1.0 - smoothstep(0.05, 0.10, d_c1)).max(1.0 - smoothstep(0.05, 0.10, d_c2)) * 0.85;
            oasis.max(canyons)
        }
        ProfilTerrain::OceanArchipel => {
            let d_volc = ((u - 0.50).powi(2) + (v - 0.50).powi(2)).sqrt();
            let d_so = ((u - 0.25).powi(2) + (v - 0.30).powi(2)).sqrt();
            let d_ne = ((u - 0.75).powi(2) + (v - 0.70).powi(2)).sqrt();
            (1.0 - smoothstep(0.06, 0.15, d_volc))
                .max(1.0 - smoothstep(0.04, 0.12, d_so))
                .max(1.0 - smoothstep(0.04, 0.12, d_ne))
        }
    };

    // Fond clairsemé (0,025) dans les grandes plaines + zones très riches (0,85..1,0)
    // dans les enclaves, berges, lacs et oasis.
    let fond_sec = 0.025;
    let intensite_patch = (fond_sec
        + (1.0 - fond_sec) * (bosquet * 0.45).max(berge * 0.96).max(coeur_enclave))
    .clamp(0.0, 1.0);
    let fert_patch = intensite_patch * (0.35 + 0.65 * fert_altitude);
    (fert_altitude + (fert_patch - fert_altitude) * patchs).clamp(0.0, 1.0)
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

    #[test]
    fn savane_contient_une_ile_enclave_reliee_par_un_isthme_et_des_patchs_fertiles() {
        let cfg = ConfigTerrain {
            actif: true,
            profil: ProfilTerrain::SavaneLac,
            patchs_nourriture: 0.80,
            ..ConfigTerrain::default()
        };
        let t = Terrain::generer(101, 400.0, 400.0, &cfg);
        assert_eq!(t.fertilites().len(), t.hauteurs().len());
        // Centre de l'île dans le lac (u=0,35, v=0,50 -> 140, 200) : terre ferme fertile !
        let centre_ile = Vec2::new(140.0, 200.0);
        assert!(
            t.est_praticable(centre_ile),
            "l'île centrale doit être praticable"
        );
        assert!(
            t.fertilite(centre_ile) > 0.75,
            "l'île centrale doit être fertile"
        );
        // Eau tout autour au nord/sud/ouest de l'île (ex. u=0,35, v=0,64 -> 140, 256).
        assert!(
            t.est_dans_l_eau(Vec2::new(140.0, 256.0)),
            "un anneau d'eau doit entourer l'île"
        );
        // Isthme à l'est (u=0,49, v=0,50 -> 196, 200) : passage sec vers la rive !
        assert!(
            !t.est_dans_l_eau(Vec2::new(196.0, 200.0)),
            "l'isthme est doit relier l'île à sec (h={})",
            t.hauteur(Vec2::new(196.0, 200.0))
        );
        // Contraste entre zones riches (>0,75) et plaines clairsemées (<0,35).
        let nb_riches = t.fertilites().iter().filter(|&&f| f > 0.75).count();
        let nb_clairs = t
            .fertilites()
            .iter()
            .filter(|&&f| f > 0.05 && f < 0.35)
            .count();
        assert!(
            nb_riches > 200 && nb_clairs > 400,
            "riches={nb_riches} clairs={nb_clairs}"
        );
    }

    #[test]
    fn foret_possede_deux_clairieres_enclaves_praticables_et_fertiles() {
        let cfg = ConfigTerrain {
            actif: true,
            profil: ProfilTerrain::ForetRiviere,
            patchs_nourriture: 0.80,
            ..ConfigTerrain::default()
        };
        let t = Terrain::generer(102, 400.0, 400.0, &cfg);
        for (nom, centre) in [
            ("enclave ouest", Vec2::new(88.0, 128.0)),
            ("enclave est", Vec2::new(312.0, 272.0)),
        ] {
            assert!(t.est_praticable(centre), "{nom} doit être praticable");
            assert!(
                t.fertilite(centre) > 0.75,
                "{nom} doit être fertile ({})",
                t.fertilite(centre)
            );
        }
    }

    #[test]
    fn aucun_piege_oscillant_au_bord_de_l_eau() {
        let cfg = ConfigTerrain {
            actif: true,
            profil: ProfilTerrain::ForetRiviere,
            hauteur_max: 24.0,
            seuil_pente_bloquant: 0.50,
            ..ConfigTerrain::default()
        };
        let t = Terrain::generer(102, 400.0, 400.0, &cfg);
        // Place un corps juste sur la rive ouest de la rivière (y=200) fonçant droit vers l'eau (+x).
        let mut x_rive = 150.0f32;
        while x_rive < 220.0 && t.est_praticable(Vec2::new(x_rive + 1.0, 200.0)) {
            x_rive += 1.0;
        }
        let mut corps = CorpsPhysique {
            position: Vec2::new(x_rive - 0.5, 200.0),
            vitesse: Vec2::new(6.0, 0.0),
            orientation: 0.0,
            vitesse_angulaire: 0.0,
            force: Vec2::ZERO,
            couple: 0.0,
            rayon: 1.4,
            masse: 1.0,
        };
        let depart = corps.position;
        for _ in 0..90 {
            let prev = corps.position;
            let (so, co) = corps.orientation.sin_cos();
            corps.vitesse = Vec2::new(co * 6.0, so * 6.0);
            corps.position = Vec2::new(
                corps.position.x + corps.vitesse.x / 30.0,
                corps.position.y + corps.vitesse.y / 30.0,
            );
            t.contraindre_corps(&mut corps, prev, 0.5);
            assert!(
                t.est_praticable(corps.position),
                "le corps ne doit jamais rester bloqué dans l'eau ({:?}, h={})",
                corps.position,
                t.hauteur(corps.position)
            );
        }
        // Il doit avoir contourné en longeant la rive (déplacement significatif) au lieu de tressauter sur place.
        assert!(
            (corps.position - depart).norme() > 5.0,
            "le corps doit longer la rive au lieu de rester piégé (dist={})",
            (corps.position - depart).norme()
        );
    }
}
