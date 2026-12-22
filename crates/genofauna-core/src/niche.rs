//! Construction de niche physique : transport/stockage de nourriture, nids et
//! abris territoriaux (étape 12).
//!
//! Ce module est pur et déterministe :
//! - `ConfigNiche` est **inactif par défaut** (`actif = false`), afin que
//!   toutes les empreintes historiques des étapes 1 à 11 restent strictement
//!   inchangées ;
//! - **Transport & stockage** : une créature peut saisir une granule au sol
//!   dans sa poche (`energie_transportee`, conservation exacte `Energie(i64)`)
//!   puis la déposer plus tard (par exemple dans son nid pour l'hiver) ;
//! - **Nids & abris** : une créature peut investir une petite fraction de son
//!   énergie dans un `Nid` physique (énergie stockée dans `energie_structure`,
//!   érodée lentement vers le `reservoir` du monde en conservation exacte).
//!   Un nid actif offre :
//!   - un abri thermique (réduction du froid et du surcoût nocturne),
//!   - une protection renforcée contre les morsures (surtout pour les juvéniles)
//!     et une dissimulation visuelle,
//!   - un bonus de défense territoriale pour les membres de l'espèce propriétaire
//!     qui repoussent un intrus,
//!   - une meilleure conservation des carcasses/caches déposées dans le nid.

use serde::{Deserialize, Serialize};

use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::geometrie::Vec2;

/// Seuil de sortie cérébrale `Niche` au-dessus duquel la créature saisit ou
/// dépose une granule (zone moyenne `[SEUIL_TRANSPORT ; SEUIL_CONSTRUIRE_NID)`).
pub const SEUIL_TRANSPORT: f32 = 0.35;

/// Seuil de sortie cérébrale `Niche` au-dessus duquel la créature construit ou
/// entretient un nid (zone haute `[SEUIL_CONSTRUIRE_NID ; 1,0]`).
pub const SEUIL_CONSTRUIRE_NID: f32 = 0.72;

/// Paramètres de la construction de niche physique (section `[niche]`, étape 12).
///
/// Inactif par défaut (`actif = false`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigNiche {
    /// Active la sortie cérébrale `Niche`, les 3 entrées internes de niche
    /// (`Transport`, `AbriNid`, `CapNid`), le transport/stockage de nourriture
    /// et la construction de nids/abris.
    pub actif: bool,

    // --- 1. Transport & stockage de nourriture ---
    /// Énergie maximale transportable simultanément par une créature (unités).
    pub energie_transport_max: f32,
    /// Coût métabolique continu par seconde lorsqu'une créature porte la charge
    /// maximale (`energie_transport_max`).
    pub cout_portage: f32,
    /// Délai minimal (secondes) entre deux actions de saisie/dépôt pour éviter
    /// les oscillations instantanées.
    pub delai_transport: f32,
    /// Multiplicateur de vitesse de pourrissement des carcasses déposées dans
    /// un nid actif (`0,25` → pourrit 4× moins vite).
    pub facteur_conservation_nid: f32,

    // --- 2. Nids & abris ---
    /// Nombre maximal de nids actifs simultanément dans un monde.
    pub max_nids: usize,
    /// Rayon physique d'un nid (unités de monde).
    pub rayon_nid: f32,
    /// Énergie structurelle maximale d'un nid à pleine intégrité (`1,0`).
    pub energie_nid_max: f32,
    /// Flux d'énergie investi par seconde lors de la construction/entretien
    /// d'un nid (transféré exactement de la créature vers `nid.energie_structure`).
    pub debit_construction_nid: f32,
    /// Érosion naturelle d'un nid par seconde (énergie rendue exactement au
    /// réservoir du monde).
    pub taux_erosion_nid: f32,
    /// Portée (unités de monde) à laquelle une créature perçoit le cap (`CapNid`)
    /// vers le nid allié le plus proche.
    pub portee_repere_nid: f32,

    // --- 3. Effets écologiques d'un nid actif (à intégrité = 1,0) ---
    /// Réduction maximale du coût du froid / nuit dans un nid allié (`0,60` → −60 %).
    pub reduction_froid_nid: f32,
    /// Réduction maximale des dégâts de morsure subis par un adulte dans un nid allié.
    pub protection_adulte_nid: f32,
    /// Réduction maximale des dégâts de morsure subis par un juvénile dans un nid allié.
    pub protection_juvenile_nid: f32,
    /// Réduction maximale de visibilité d'une créature abritée dans un nid allié.
    pub dissimulation_nid: f32,
    /// Bonus multiplicatif maximal de dégâts infligés par un défenseur sur un
    /// intrus dans son nid (`0,35` → +35 %).
    pub bonus_defense_nid: f32,
    /// Protège les granules stockées dans un nid solide (`intégrité ≥ 0,25`)
    /// contre le pillage par des créatures d'une autre espèce (passage 12b).
    pub protection_caches_nid: bool,
    /// Permet le nourrissage direct des juvéniles alliés présents dans le nid
    /// lors d'un dépôt de nourriture (soin parental exact `Energie(i64)`, passage 12b).
    pub soin_juveniles_nid: bool,
}

impl Default for ConfigNiche {
    fn default() -> Self {
        Self {
            actif: false,
            energie_transport_max: 25.0,
            cout_portage: 0.10,
            delai_transport: 1.0,
            facteur_conservation_nid: 0.25,
            max_nids: 40,
            rayon_nid: 7.5,
            energie_nid_max: 40.0,
            debit_construction_nid: 2.0,
            taux_erosion_nid: 0.045,
            portee_repere_nid: 18.0,
            reduction_froid_nid: 0.75,
            protection_adulte_nid: 0.40,
            protection_juvenile_nid: 0.70,
            dissimulation_nid: 0.55,
            bonus_defense_nid: 0.45,
            protection_caches_nid: true,
            soin_juveniles_nid: true,
        }
    }
}

impl ConfigNiche {
    /// Vérifie la cohérence des paramètres de `[niche]`.
    pub fn valider(&self) -> Result<(), String> {
        for (nom, val) in [
            ("niche.energie_transport_max", self.energie_transport_max),
            ("niche.rayon_nid", self.rayon_nid),
            ("niche.energie_nid_max", self.energie_nid_max),
            ("niche.debit_construction_nid", self.debit_construction_nid),
            ("niche.portee_repere_nid", self.portee_repere_nid),
        ] {
            if !val.is_finite() || val <= 0.0 {
                return Err(format!("{nom} doit être strictement positif ({val})"));
            }
        }
        for (nom, val) in [
            ("niche.cout_portage", self.cout_portage),
            ("niche.delai_transport", self.delai_transport),
            ("niche.taux_erosion_nid", self.taux_erosion_nid),
            ("niche.bonus_defense_nid", self.bonus_defense_nid),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 ({val})"));
            }
        }
        for (nom, val) in [
            (
                "niche.facteur_conservation_nid",
                self.facteur_conservation_nid,
            ),
            ("niche.reduction_froid_nid", self.reduction_froid_nid),
            ("niche.protection_adulte_nid", self.protection_adulte_nid),
            (
                "niche.protection_juvenile_nid",
                self.protection_juvenile_nid,
            ),
            ("niche.dissimulation_nid", self.dissimulation_nid),
        ] {
            if !val.is_finite() || !(0.0..=0.95).contains(&val) {
                return Err(format!("{nom} doit être dans [0 ; 0,95] ({val})"));
            }
        }
        Ok(())
    }

    /// Nombre d'entrées internes supplémentaires ajoutées au cerveau (`3` si
    /// actif : `Transport`, `AbriNid`, `CapNid` ; `0` sinon).
    #[inline]
    pub fn entrees_supplementaires(&self) -> usize {
        if self.actif { 3 } else { 0 }
    }

    /// Nombre de sorties supplémentaires ajoutées au cerveau (`1` pour `Niche`
    /// si actif, `0` sinon).
    #[inline]
    pub fn sorties_supplementaires(&self) -> usize {
        usize::from(self.actif)
    }
}

/// Un nid ou abri construit par une créature et entretenu par sa lignée/espèce.
///
/// L'énergie investie dans la construction est stockée exactement dans
/// `energie_structure` et retourne progressivement au réservoir du monde lors
/// de l'érosion (conservation exacte `Energie(i64)`).
#[derive(Debug, Clone, PartialEq)]
pub struct Nid {
    pub id: Identifiant,
    pub position: Vec2,
    pub rayon: f32,
    /// Énergie structurelle exacte du nid (`> 0` tant qu'il existe).
    pub energie_structure: Energie,
    /// Identifiant d'espèce propriétaire (`0` si spéciation inactive).
    pub espece_id: u32,
    /// Fondateur de la lignée propriétaire (repli si `espece_id == 0`).
    pub fondateur: Identifiant,
    /// Âge du nid, en pas.
    pub age: u64,
    /// Nombre cumulé de dépôts de nourriture effectués dans ce nid.
    pub depots_caches: u32,
}

impl Nid {
    /// Intégrité normalisée du nid dans `[0 ; 1]`.
    #[inline]
    pub fn integrite(&self, energie_nid_max: f32) -> f32 {
        if energie_nid_max <= 0.0 {
            return 0.0;
        }
        (self.energie_structure.en_unites() as f32 / energie_nid_max).clamp(0.0, 1.0)
    }

    /// Vrai si une créature `(espece_id, fondateur)` est alliée à ce nid.
    #[inline]
    pub fn est_allie(&self, espece_id: u32, fondateur: Identifiant) -> bool {
        if self.espece_id > 0 && espece_id > 0 {
            self.espece_id == espece_id
        } else {
            self.fondateur == fondateur
        }
    }

    /// Degré d'abri à la position `pos`, dans `[0 ; 1]` (`0` hors du rayon,
    /// maximal au centre et proportionnel à l'intégrité du nid).
    #[inline]
    pub fn qualite_abri(&self, pos: Vec2, energie_nid_max: f32) -> f32 {
        let d = (self.position - pos).norme();
        if d >= self.rayon || self.rayon <= 0.0 {
            return 0.0;
        }
        let facteur_radial = (1.0 - d / self.rayon).clamp(0.0, 1.0);
        // Même près du bord intérieur, un nid solide reste protecteur (planche 0,5 + 0,5 radial).
        self.integrite(energie_nid_max) * (0.5 + 0.5 * facteur_radial)
    }
}

/// Calcule le cap relatif normalisé dans `[−1 ; +1]` vers le nid allié le plus
/// proche dans `portee_repere_nid` (`> 0` à gauche, `< 0` à droite, `0` si
/// aucun nid allié à portée), ainsi que la qualité d'abri à la position courante.
pub fn percevoir_nids_allies(
    nids: &[Nid],
    pos: Vec2,
    orientation: f32,
    espece_id: u32,
    fondateur: Identifiant,
    cfg: &ConfigNiche,
) -> (f32, f32) {
    if !cfg.actif || nids.is_empty() {
        return (0.0, 0.0);
    }
    let mut meilleur_abri = 0.0f32;
    let mut meilleure_dist = cfg.portee_repere_nid;
    let mut meilleur_nid: Option<&Nid> = None;

    for nid in nids {
        if !nid.est_allie(espece_id, fondateur) {
            continue;
        }
        let d = (nid.position - pos).norme();
        if d < nid.rayon {
            let abri = nid.qualite_abri(pos, cfg.energie_nid_max);
            if abri > meilleur_abri {
                meilleur_abri = abri;
            }
        }
        if d < meilleure_dist && nid.energie_structure > Energie::ZERO {
            meilleure_dist = d;
            meilleur_nid = Some(nid);
        }
    }

    let cap = match meilleur_nid {
        Some(nid) if meilleure_dist > 1e-4 => {
            let dx = nid.position.x - pos.x;
            let dy = nid.position.y - pos.y;
            let angle_absolu = dy.atan2(dx);
            let angle_rel = (angle_absolu - orientation).sin();
            let attenuation = (1.0 - meilleure_dist / cfg.portee_repere_nid).clamp(0.15, 1.0);
            (angle_rel * attenuation).clamp(-1.0, 1.0)
        }
        _ => 0.0,
    };

    (meilleur_abri, cap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let cfg = ConfigNiche::default();
        assert!(!cfg.actif);
        assert_eq!(cfg.entrees_supplementaires(), 0);
        assert_eq!(cfg.sorties_supplementaires(), 0);
        assert!(cfg.valider().is_ok());
    }

    #[test]
    fn nid_integrite_abri_et_cap_directionnel() {
        let cfg = ConfigNiche {
            actif: true,
            ..ConfigNiche::default()
        };
        let nid = Nid {
            id: 1,
            position: Vec2::new(10.0, 20.0),
            rayon: cfg.rayon_nid,
            energie_structure: Energie::depuis_unites(40.0),
            espece_id: 7,
            fondateur: 1,
            age: 0,
            depots_caches: 0,
        };
        assert!((nid.integrite(cfg.energie_nid_max) - 1.0).abs() < 1e-5);
        assert!(nid.est_allie(7, 99));
        assert!(!nid.est_allie(8, 1));

        // Créature au centre du nid : abri maximal.
        let (abri_centre, _) = percevoir_nids_allies(
            std::slice::from_ref(&nid),
            Vec2::new(10.0, 20.0),
            0.0,
            7,
            1,
            &cfg,
        );
        assert!((abri_centre - 1.0).abs() < 1e-5);

        // Créature à l'ouest regardant vers l'est (0 rad), nid à 12 u au nord → cap > 0 (à gauche).
        let (abri_loin, cap_gauche) = percevoir_nids_allies(
            std::slice::from_ref(&nid),
            Vec2::new(10.0, 8.0),
            0.0,
            7,
            1,
            &cfg,
        );
        assert_eq!(abri_loin, 0.0);
        assert!(
            cap_gauche > 0.2,
            "nid à gauche à portée courte doit donner cap > 0, eu {cap_gauche}"
        );

        // Même nid à droite (orientation = pi) → cap < 0.
        let (_, cap_droite) = percevoir_nids_allies(
            &[nid],
            Vec2::new(10.0, 8.0),
            std::f32::consts::PI,
            7,
            1,
            &cfg,
        );
        assert!(
            cap_droite < -0.2,
            "nid à droite doit donner cap < 0, eu {cap_droite}"
        );
    }
}
