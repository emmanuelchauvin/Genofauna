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
        Ok(())
    }

    /// Entrées neuronales ajoutées (`3` si actif : `PorteOutil`, `CapOutil`,
    /// `CapCoque` ; `0` sinon).
    #[inline]
    pub fn entrees_supplementaires(&self) -> usize {
        if self.actif { 3 } else { 0 }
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
}
