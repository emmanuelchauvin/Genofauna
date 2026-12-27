//! Objets manipulables & outils simples (étape 17c — brique physique neutre
//! du **Palier 3**, `IG 3 000 – 3 999`).
//!
//! Principes stricts :
//! - **100 % opt-in** (`ConfigOutils::actif = false` par défaut → toutes les
//!   empreintes historiques des étapes 1 à 17b restent strictement inchangées) ;
//! - **Zéro comportement scripté** : la créature perçoit uniquement trois
//!   signaux neutres (`PorteOutil ∈ {0, 1}`, `CapOutil ∈ [−1 ; +1]` vers la
//!   pierre libre la plus proche, `CapCoque ∈ [−1 ; +1]` vers la coque dure la
//!   plus proche) et dispose d'une sortie continue `ActionOutil ∈ [0 ; 1]` ;
//! - **Conservation exacte de l'énergie (`Energie(i64)`)** :
//!   - les pierres (`ObjetOutil`) sont inertes (0 énergie) et soumises à un coût
//!     métabolique de portage honnête (`cout_port_outil`) reversé au réservoir ;
//!   - les coques dures (`CoqueDure`) prélèvent leur énergie exacte dans le
//!     réservoir à l'apparition et la libèrent intégralement en granules
//!     comestibles lorsqu'elles sont cassées par une pierre (ou la rendent au
//!     réservoir si elles expirent).

use serde::{Deserialize, Serialize};

use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::geometrie::Vec2;

/// Seuil de sortie cérébrale `ActionOutil` au-dessus duquel une créature saisit
/// une pierre libre au contact.
pub const SEUIL_SAISIR_OUTIL: f32 = 0.55;

/// Seuil de sortie cérébrale `ActionOutil` sous lequel une créature lâche la
/// pierre qu'elle transporte.
pub const SEUIL_LACHER_OUTIL: f32 = 0.20;

/// Seuil minimal de `ActionOutil` permettant de frapper/casser une coque dure
/// avec la pierre portée (même à vitesse nulle).
pub const SEUIL_FRAPPER_OUTIL: f32 = 0.45;

/// Paramètres physiques des objets manipulables et coques dures (section
/// `[outils]`, inactif par défaut).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigOutils {
    /// Active les pierres manipulables, les coques dures, les 3 entrées
    /// (`PorteOutil`, `CapOutil`, `CapCoque`) et la sortie `ActionOutil`.
    pub actif: bool,
    /// Nombre cible de pierres manipulables présentes dans le monde.
    pub nombre_pierres: usize,
    /// Nombre maximal de coques dures simultanément présentes dans le monde.
    pub nombre_coques: usize,
    /// Rayon physique d'une pierre (unités de monde).
    pub rayon_pierre: f32,
    /// Rayon physique d'une coque dure (unités de monde).
    pub rayon_coque: f32,
    /// Énergie exacte contenue dans chaque coque dure (unités, prélevée au réservoir).
    pub energie_coque: f32,
    /// Cadence d'apparition des coques dures (coques par seconde simulée, tant que
    /// `coques.len() < nombre_coques` et que le réservoir suffit).
    pub debit_coques: f32,
    /// Portée de perception des pierres et coques (unités de monde).
    pub portee_perception: f32,
    /// Coût métabolique continu par seconde lors du portage d'une pierre.
    pub cout_port_outil: f32,
    /// Délai minimal (secondes) entre deux actions saisie/lâcher pour éviter
    /// les oscillations instantanées.
    pub delai_action: f32,
    /// Active la perception stéréo bilatérale des pierres et coques
    /// (`OutilGauche`, `OutilDroite`, `CoqueGauche`, `CoqueDroite` ∈ `[0 ; 1]`,
    /// étape 17c-stereo ; `false` par défaut → empreintes antérieures intactes).
    pub perception_stereo: bool,
    /// Seuil de `ActionOutil` pour saisir une pierre libre au contact
    /// (défaut `SEUIL_SAISIR_OUTIL = 0,55`).
    pub seuil_saisir: f32,
    /// Seuil de `ActionOutil` pour frapper une coque dure avec la pierre portée
    /// (défaut `SEUIL_FRAPPER_OUTIL = 0,45`).
    pub seuil_frapper: f32,
}

impl Default for ConfigOutils {
    fn default() -> Self {
        Self {
            actif: false,
            nombre_pierres: 24,
            nombre_coques: 24,
            rayon_pierre: 0.75,
            rayon_coque: 1.15,
            energie_coque: 45.0,
            debit_coques: 0.08,
            portee_perception: 28.0,
            cout_port_outil: 0.14,
            delai_action: 0.6,
            perception_stereo: false,
            seuil_saisir: SEUIL_SAISIR_OUTIL,
            seuil_frapper: SEUIL_FRAPPER_OUTIL,
        }
    }
}

impl ConfigOutils {
    /// Vérifie la cohérence des paramètres de `[outils]`.
    pub fn valider(&self) -> Result<(), String> {
        for (nom, val) in [
            ("outils.rayon_pierre", self.rayon_pierre),
            ("outils.rayon_coque", self.rayon_coque),
            ("outils.energie_coque", self.energie_coque),
            ("outils.portee_perception", self.portee_perception),
        ] {
            if !val.is_finite() || val <= 0.0 {
                return Err(format!("{nom} doit être strictement positif ({val})"));
            }
        }
        for (nom, val) in [
            ("outils.debit_coques", self.debit_coques),
            ("outils.cout_port_outil", self.cout_port_outil),
            ("outils.delai_action", self.delai_action),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 ({val})"));
            }
        }
        for (nom, val) in [
            ("outils.seuil_saisir", self.seuil_saisir),
            ("outils.seuil_frapper", self.seuil_frapper),
        ] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(format!("{nom} doit être dans [0 ; 1] ({val})"));
            }
        }
        Ok(())
    }

    /// Entrées neuronales ajoutées (`3` si actif seul, `7` si
    /// `actif && perception_stereo`, `0` sinon).
    #[inline]
    pub fn entrees_supplementaires(&self) -> usize {
        if !self.actif {
            0
        } else if self.perception_stereo {
            7
        } else {
            3
        }
    }

    /// Sorties neuronales ajoutées (`1` si actif : `ActionOutil` ; `0` sinon).
    #[inline]
    pub fn sorties_supplementaires(&self) -> usize {
        usize::from(self.actif)
    }
}

/// Objet manipulable inerte (pierre) pouvant être saisi, transporté et utilisé
/// pour briser une [`CoqueDure`]. Contient 0 énergie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjetOutil {
    pub id: Identifiant,
    pub position: Vec2,
    pub rayon: f32,
    /// Identifiant de la créature qui porte actuellement la pierre, ou `None` au sol.
    pub porteur: Option<Identifiant>,
}

/// Ressource blindée riche en énergie, impossible à consommer à mains nues :
/// ne se brise en granules comestibles qu'au contact d'une pierre manipulée.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoqueDure {
    pub id: Identifiant,
    pub position: Vec2,
    pub rayon: f32,
    /// Énergie exacte immobilisée dans la coque (comptée dans le budget global).
    pub energie: Energie,
}

/// Calcule les 3 entrées neutres d'outils `(porte_outil, cap_outil, cap_coque)` :
/// - `porte_outil` : `1,0` si la créature porte une pierre, `0,0` sinon ;
/// - `cap_outil ∈ [−1 ; +1]` : direction relative (`sin Δθ × proximité`) vers la
///   pierre libre la plus proche dans `portee_perception` (`0,0` si déjà porteur) ;
/// - `cap_coque ∈ [−1 ; +1]` : direction relative (`sin Δθ × proximité`) vers la
///   coque dure la plus proche dans `portee_perception`.
///
/// Bris d'égalité strictement déterministe sur l'identifiant croissant.
pub fn percevoir_outils(
    objets: &[ObjetOutil],
    coques: &[CoqueDure],
    pos: Vec2,
    orientation: f32,
    porte_deja: bool,
    cfg: &ConfigOutils,
) -> (f32, f32, f32) {
    if !cfg.actif || cfg.portee_perception <= 0.0 {
        return (0.0, 0.0, 0.0);
    }
    let porte_val = if porte_deja { 1.0 } else { 0.0 };
    let portee = cfg.portee_perception;
    let r2_max = portee * portee;

    let cap_outil = if porte_deja || objets.is_empty() {
        0.0
    } else {
        let mut best_d2 = r2_max;
        let mut best_id = Identifiant::MAX;
        let mut best_pos: Option<Vec2> = None;
        for o in objets {
            if o.porteur.is_some() {
                continue;
            }
            let d2 = (o.position - pos).norme_carre();
            if d2 < best_d2 || (d2 == best_d2 && o.id < best_id) {
                best_d2 = d2;
                best_id = o.id;
                best_pos = Some(o.position);
            }
        }
        if let Some(p) = best_pos {
            let d = best_d2.sqrt();
            let prox = (1.0 - d / portee).clamp(0.25, 1.0);
            let angle_rel = ((p.y - pos.y).atan2(p.x - pos.x) - orientation).sin();
            (angle_rel * prox).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };

    let cap_coque = if coques.is_empty() {
        0.0
    } else {
        let mut best_d2 = r2_max;
        let mut best_id = Identifiant::MAX;
        let mut best_pos: Option<Vec2> = None;
        for c in coques {
            let d2 = (c.position - pos).norme_carre();
            if d2 < best_d2 || (d2 == best_d2 && c.id < best_id) {
                best_d2 = d2;
                best_id = c.id;
                best_pos = Some(c.position);
            }
        }
        if let Some(p) = best_pos {
            let d = best_d2.sqrt();
            let prox = (1.0 - d / portee).clamp(0.25, 1.0);
            let angle_rel = ((p.y - pos.y).atan2(p.x - pos.x) - orientation).sin();
            (angle_rel * prox).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    };

    (porte_val, cap_outil, cap_coque)
}

/// Perception stéréo bilatérale des outils et coques (étape 17c-stereo) :
/// renvoie `(porte, cap_outil, cap_coque, outil_g, outil_d, coque_g, coque_d)`.
///
/// Contrairement au seul sinus `cap_*` (qui s'annule droit devant), les paires
/// `(outil_g, outil_d)` et `(coque_g, coque_d)` dans `[0 ; 1]` restent fortes
/// droit devant (`prox × cos(±45°)`), éliminant toute ambiguïté entre « droit
/// devant » et « absent ».
#[allow(clippy::too_many_arguments)]
pub fn percevoir_outils_stereo(
    objets: &[ObjetOutil],
    coques: &[CoqueDure],
    pos: Vec2,
    orientation: f32,
    sin_ori: f32,
    cos_ori: f32,
    porte_deja: bool,
    cfg: &ConfigOutils,
) -> (f32, f32, f32, f32, f32, f32, f32) {
    if !cfg.actif || cfg.portee_perception <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    }
    const C45: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let porte_val = if porte_deja { 1.0 } else { 0.0 };
    let portee = cfg.portee_perception;
    let r2_max = portee * portee;

    let projeter = |cible: Vec2, d: f32| -> (f32, f32, f32) {
        let prox = (1.0 - d / portee).clamp(0.25, 1.0);
        let dx = cible.x - pos.x;
        let dy = cible.y - pos.y;
        let cap = ((dy.atan2(dx) - orientation).sin() * prox).clamp(-1.0, 1.0);
        if d < 1e-6 {
            return (cap, prox * C45, prox * C45);
        }
        let inv_d = 1.0 / d;
        let nx = (dx * cos_ori + dy * sin_ori) * inv_d;
        let ny = (-dx * sin_ori + dy * cos_ori) * inv_d;
        let g = (prox * (nx * C45 + ny * C45).max(0.0)).clamp(0.0, 1.0);
        let dr = (prox * (nx * C45 - ny * C45).max(0.0)).clamp(0.0, 1.0);
        (cap, g, dr)
    };

    let (cap_outil, outil_g, outil_d) = if porte_deja || objets.is_empty() {
        (0.0, 0.0, 0.0)
    } else {
        let mut best_d2 = r2_max;
        let mut best_id = Identifiant::MAX;
        let mut best_pos: Option<Vec2> = None;
        for o in objets {
            if o.porteur.is_some() {
                continue;
            }
            let d2 = (o.position - pos).norme_carre();
            if d2 < best_d2 || (d2 == best_d2 && o.id < best_id) {
                best_d2 = d2;
                best_id = o.id;
                best_pos = Some(o.position);
            }
        }
        if let Some(p) = best_pos {
            projeter(p, best_d2.sqrt())
        } else {
            (0.0, 0.0, 0.0)
        }
    };

    let (cap_coque, coque_g, coque_d) = if coques.is_empty() {
        (0.0, 0.0, 0.0)
    } else {
        let mut best_d2 = r2_max;
        let mut best_id = Identifiant::MAX;
        let mut best_pos: Option<Vec2> = None;
        for c in coques {
            let d2 = (c.position - pos).norme_carre();
            if d2 < best_d2 || (d2 == best_d2 && c.id < best_id) {
                best_d2 = d2;
                best_id = c.id;
                best_pos = Some(c.position);
            }
        }
        if let Some(p) = best_pos {
            projeter(p, best_d2.sqrt())
        } else {
            (0.0, 0.0, 0.0)
        }
    };

    (
        porte_val, cap_outil, cap_coque, outil_g, outil_d, coque_g, coque_d,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let cfg = ConfigOutils::default();
        assert!(!cfg.actif);
        assert_eq!(cfg.entrees_supplementaires(), 0);
        assert_eq!(cfg.sorties_supplementaires(), 0);
        assert!(cfg.valider().is_ok());
    }

    #[test]
    fn perception_outils_indique_gauche_et_droite() {
        let cfg = ConfigOutils {
            actif: true,
            portee_perception: 30.0,
            ..Default::default()
        };
        let pierres = vec![ObjetOutil {
            id: 1,
            position: Vec2::new(50.0, 60.0), // +y = gauche quand orientation = 0
            rayon: 0.75,
            porteur: None,
        }];
        let coques = vec![CoqueDure {
            id: 2,
            position: Vec2::new(50.0, 40.0), // -y = droite quand orientation = 0
            rayon: 1.15,
            energie: Energie::depuis_unites(45.0),
        }];
        let (porte, cap_o, cap_c) =
            percevoir_outils(&pierres, &coques, Vec2::new(50.0, 50.0), 0.0, false, &cfg);
        assert_eq!(porte, 0.0);
        assert!(
            cap_o > 0.5,
            "pierre à gauche doit donner cap_o > 0 ({cap_o})"
        );
        assert!(
            cap_c < -0.5,
            "coque à droite doit donner cap_c < 0 ({cap_c})"
        );

        let (porte2, cap_o2, cap_c2) =
            percevoir_outils(&pierres, &coques, Vec2::new(50.0, 50.0), 0.0, true, &cfg);
        assert_eq!(porte2, 1.0);
        assert_eq!(cap_o2, 0.0, "cap_outil nul quand on porte déjà une pierre");
        assert!(cap_c2 < -0.5);
    }

    #[test]
    fn perception_outils_stereo_leve_ambiguite_droit_devant() {
        let cfg = ConfigOutils {
            actif: true,
            perception_stereo: true,
            portee_perception: 30.0,
            ..Default::default()
        };
        assert_eq!(cfg.entrees_supplementaires(), 7);
        let pierres = vec![ObjetOutil {
            id: 1,
            position: Vec2::new(54.0, 50.0), // pile droit devant
            rayon: 0.75,
            porteur: None,
        }];
        let coques = vec![CoqueDure {
            id: 2,
            position: Vec2::new(55.0, 45.0), // devant à droite
            rayon: 1.15,
            energie: Energie::depuis_unites(45.0),
        }];
        let (_, cap_o, _, og, od, cg, cd) = percevoir_outils_stereo(
            &pierres,
            &coques,
            Vec2::new(50.0, 50.0),
            0.0,
            0.0,
            1.0,
            false,
            &cfg,
        );
        assert!(cap_o.abs() < 1e-4, "cap_o vaut 0 droit devant");
        assert!(
            og > 0.5 && od > 0.5 && (og - od).abs() < 1e-4,
            "droit devant : outil_g et outil_d doivent être tous deux forts ({og}, {od})"
        );
        assert!(
            cd > 0.5 && cg < 0.05,
            "coque devant-droite : coque_d fort et coque_g faible ({cg}, {cd})"
        );
    }
}
