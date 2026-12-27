//! Physique combinatoire unifiée (`ObjetPhysique`, étape 18c — Substrat V2.3,
//! brique physique neutre des **Paliers 3 OOD & 4**, `IG 4 000 – 4 999`).
//!
//! Principes stricts :
//! - **100 % opt-in** (`ConfigObjetsPhysiques::actif = false` par défaut → toutes
//!   les empreintes historiques des étapes 1 à 18b restent bit-à-bit intactes) ;
//! - **Aucune typologie métier codée en dur** : un seul type [`ObjetPhysique`]
//!   aux propriétés continues (`masse`, `durete`, `integrite`, `bloquant`,
//!   `energie_interne`, `ancre`/`lie_a`) et **3 actions génériques**
//!   (`Prehension`, `Impulsion`, `Liaison`) ;
//! - **Coopération physique naturelle (Palier 4)** : lorsqu'un objet dépasse
//!   `masse_solo_max` et/ou `durete > seuil_solo`, une créature isolée ne peut
//!   ni le porter, ni vaincre sa friction statique, ni le fracturer seule ;
//!   l'addition vectorielle des impulsions de **≥ 2 créatures** franchit le seuil
//!   physique sans aucun script de rôle ;
//! - **Conservation exacte de l'énergie (`Energie(i64)`)** : toute énergie
//!   interne d'objet provient du réservoir et y retourne (ou se libère en
//!   granules comestibles à la fracture) ; toute énergie de liaison provient
//!   du bâtisseur et s'érode exactement vers le réservoir.

use serde::{Deserialize, Serialize};

use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::geometrie::Vec2;
use crate::physique::CorpsPhysique;

/// Seuil de sortie cérébrale `Prehension` pour saisir un objet portable.
pub const SEUIL_PREHENSION_DEFAUT: f32 = 0.40;
/// Seuil d'hystérésis sous lequel la créature relâche l'objet porté.
pub const SEUIL_RELACHEMENT_DEFAUT: f32 = 0.15;
/// Seuil de sortie cérébrale `Impulsion` pour pousser / percuter un objet.
pub const SEUIL_IMPULSION_DEFAUT: f32 = 0.30;
/// Seuil de sortie cérébrale `Liaison` pour ancrer / lier un objet.
pub const SEUIL_LIAISON_DEFAUT: f32 = 0.55;

/// Paramètres physiques de la section `[objets_physiques]` (inactif par défaut).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigObjetsPhysiques {
    /// Active la physique combinatoire unifiée (`8` entrées neutres, `3` sorties
    /// génériques `Prehension`, `Impulsion`, `Liaison`).
    pub actif: bool,
    /// Nombre cible d'objets légers portables inertes (`masse ≈ 1,0`, `durete = 5,0`).
    pub nombre_legers: usize,
    /// Nombre maximal d'objets moyens énergétiques fracturables à l'outil (`masse ≈ 2,8`).
    pub nombre_moyens: usize,
    /// Nombre maximal d'objets lourds coopératifs (`masse ≈ 8,0 > masse_solo_max`).
    pub nombre_lourds: usize,
    /// Masse maximale portable par une seule créature (`Prehension`).
    pub masse_portage_max: f32,
    /// Masse maximale déplaçable ou fracturable par une créature isolée.
    pub masse_solo_max: f32,
    /// Coefficient de friction statique : seuil d'impulsion `friction_statique × masse`.
    pub friction_statique: f32,
    /// Amortissement linéaire de vitesse des objets libres au sol (par seconde).
    pub amortissement_vitesse: f32,
    /// Énergie exacte immobilisée dans un objet moyen fracturable (u).
    pub energie_objet_moyen: f32,
    /// Énergie exacte immobilisée dans un objet lourd coopératif (u).
    pub energie_objet_lourd: f32,
    /// Cadence d'apparition d'objets moyens énergétiques (objets / s simulée).
    pub debit_moyens: f32,
    /// Cadence d'apparition d'objets lourds coopératifs (objets / s simulée).
    pub debit_lourds: f32,
    /// Portée de perception stéréo des objets physiques (u).
    pub portee_perception: f32,
    /// Coût métabolique continu par seconde de portage par unité de masse.
    pub cout_portage_par_masse: f32,
    /// Coût métabolique par seconde d'une impulsion maximale (`Impulsion = 1,0`).
    pub cout_impulsion: f32,
    /// Énergie exacte investie lors d'une action `Liaison` (ancrage/assemblage).
    pub cout_liaison: f32,
    /// Taux d'érosion (unités / s) de `energie_liaison` reversée au réservoir.
    pub erosion_liaison_par_s: f32,
    /// Rayon d'abri thermique offert autour d'un objet ancré/lié (u).
    pub rayon_abri_liaison: f32,
    /// Réduction maximale du coût de froid à l'abri d'objets ancrés (`[0 ; 0,85]`).
    pub reduction_froid_liaison: f32,
    /// Distance maximale entre deux objets pour créer une liaison physique (u).
    pub portee_liaison: f32,
    /// Délai anti-oscillation (secondes) entre saisie/relâchement ou liaisons.
    pub delai_action: f32,
    /// Seuil d'activation de `Prehension` (`[0 ; 1]`).
    pub seuil_prehension: f32,
    /// Seuil d'activation de `Impulsion` (`[0 ; 1]`).
    pub seuil_impulsion: f32,
    /// Seuil d'activation de `Liaison` (`[0 ; 1]`).
    pub seuil_liaison: f32,
}

impl Default for ConfigObjetsPhysiques {
    fn default() -> Self {
        Self {
            actif: false,
            nombre_legers: 36,
            nombre_moyens: 30,
            nombre_lourds: 16,
            masse_portage_max: 2.0,
            masse_solo_max: 4.5,
            friction_statique: 0.22,
            amortissement_vitesse: 3.5,
            energie_objet_moyen: 70.0,
            energie_objet_lourd: 160.0,
            debit_moyens: 0.25,
            debit_lourds: 0.12,
            portee_perception: 34.0,
            cout_portage_par_masse: 0.025,
            cout_impulsion: 0.10,
            cout_liaison: 12.0,
            erosion_liaison_par_s: 0.04,
            rayon_abri_liaison: 6.5,
            reduction_froid_liaison: 0.65,
            portee_liaison: 6.0,
            delai_action: 0.45,
            seuil_prehension: SEUIL_PREHENSION_DEFAUT,
            seuil_impulsion: SEUIL_IMPULSION_DEFAUT,
            seuil_liaison: SEUIL_LIAISON_DEFAUT,
        }
    }
}

impl ConfigObjetsPhysiques {
    /// Vérifie la cohérence des paramètres de `[objets_physiques]`.
    pub fn valider(&self) -> Result<(), String> {
        for (nom, val) in [
            ("objets_physiques.masse_portage_max", self.masse_portage_max),
            ("objets_physiques.masse_solo_max", self.masse_solo_max),
            ("objets_physiques.friction_statique", self.friction_statique),
            (
                "objets_physiques.amortissement_vitesse",
                self.amortissement_vitesse,
            ),
            (
                "objets_physiques.energie_objet_moyen",
                self.energie_objet_moyen,
            ),
            (
                "objets_physiques.energie_objet_lourd",
                self.energie_objet_lourd,
            ),
            ("objets_physiques.portee_perception", self.portee_perception),
            ("objets_physiques.cout_liaison", self.cout_liaison),
            (
                "objets_physiques.rayon_abri_liaison",
                self.rayon_abri_liaison,
            ),
            ("objets_physiques.portee_liaison", self.portee_liaison),
        ] {
            if !val.is_finite() || val <= 0.0 {
                return Err(format!("{nom} doit être strictement positif ({val})"));
            }
        }
        for (nom, val) in [
            ("objets_physiques.debit_moyens", self.debit_moyens),
            ("objets_physiques.debit_lourds", self.debit_lourds),
            (
                "objets_physiques.cout_portage_par_masse",
                self.cout_portage_par_masse,
            ),
            ("objets_physiques.cout_impulsion", self.cout_impulsion),
            (
                "objets_physiques.erosion_liaison_par_s",
                self.erosion_liaison_par_s,
            ),
            ("objets_physiques.delai_action", self.delai_action),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 ({val})"));
            }
        }
        if !self.reduction_froid_liaison.is_finite()
            || !(0.0..=0.90).contains(&self.reduction_froid_liaison)
        {
            return Err(format!(
                "objets_physiques.reduction_froid_liaison doit être dans [0 ; 0,90] ({})",
                self.reduction_froid_liaison
            ));
        }
        for (nom, val) in [
            ("objets_physiques.seuil_prehension", self.seuil_prehension),
            ("objets_physiques.seuil_impulsion", self.seuil_impulsion),
            ("objets_physiques.seuil_liaison", self.seuil_liaison),
        ] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(format!("{nom} doit être dans [0 ; 1] ({val})"));
            }
        }
        Ok(())
    }

    /// Entrées neuronales ajoutées (`8` si actif, `0` sinon).
    #[inline]
    pub fn entrees_supplementaires(&self) -> usize {
        if self.actif { 8 } else { 0 }
    }

    /// Sorties neuronales ajoutées (`3` si actif : `Prehension`, `Impulsion`, `Liaison`).
    #[inline]
    pub fn sorties_supplementaires(&self) -> usize {
        if self.actif { 3 } else { 0 }
    }
}

/// Entité physique unifiée aux propriétés continues (aucune catégorie codée en dur).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjetPhysique {
    pub id: Identifiant,
    pub position: Vec2,
    pub vitesse: Vec2,
    pub rayon: f32,
    /// Masse continue (`~1,0` portable, `~2,8` moyen, `~8,0` lourd coopératif).
    pub masse: f32,
    /// Seuil d'impact cinétique minimal pour entamer l'intégrité (`> 0`).
    pub durete: f32,
    /// Intégrité structurelle restante dans `[0 ; 1]` (`0` = fracture et libération d'énergie).
    pub integrite: f32,
    /// Si vrai et libre au sol, repousse physiquement les corps (blocage / mur / barrage).
    pub bloquant: bool,
    /// Énergie exacte immobilisée à l'intérieur (prélevée au réservoir à la création).
    pub energie_interne: Energie,
    /// Créature qui porte actuellement cet objet, ou `None` au sol.
    pub porteur: Option<Identifiant>,
    /// Identifiant d'un autre objet auquel celui-ci est lié physiquement (`Liaison`).
    pub lie_a: Option<Identifiant>,
    /// Vrai si l'objet est ancré au sol ou lié (résiste au glissement et offre un abri thermique).
    pub ancre: bool,
    /// Énergie structurelle de liaison/ancrage (s'érode exactement vers le réservoir).
    pub energie_liaison: Energie,
    /// Cumul transitoire d'impulsions vectorielles sur le pas courant (hors persistance).
    pub impulsion_pas: Vec2,
    /// Cumul transitoire d'impacts cinétiques sur le pas courant.
    pub impact_pas: f32,
    /// Nombre de créatures distinctes poussant/percutant cet objet au pas courant.
    pub nb_acteurs_pas: u8,
}

impl ObjetPhysique {
    /// Construit un objet léger portable inerte (pierre/bloc de construction, 0 énergie).
    pub fn leger(id: Identifiant, position: Vec2) -> Self {
        Self {
            id,
            position,
            vitesse: Vec2::ZERO,
            rayon: 0.75,
            masse: 1.0,
            durete: 5.0,
            integrite: 1.0,
            bloquant: true,
            energie_interne: Energie::ZERO,
            porteur: None,
            lie_a: None,
            ancre: false,
            energie_liaison: Energie::ZERO,
            impulsion_pas: Vec2::ZERO,
            impact_pas: 0.0,
            nb_acteurs_pas: 0,
        }
    }

    /// Construit un objet moyen énergétique fracturable à l'aide d'un objet léger
    /// (généralisation OOD Palier 3) mais résistant à mains nues.
    pub fn moyen_energetique(id: Identifiant, position: Vec2, energie: Energie) -> Self {
        Self {
            id,
            position,
            vitesse: Vec2::ZERO,
            rayon: 1.15,
            masse: 2.8,
            durete: 0.85,
            integrite: 1.0,
            bloquant: true,
            energie_interne: energie,
            porteur: None,
            lie_a: None,
            ancre: false,
            energie_liaison: Energie::ZERO,
            impulsion_pas: Vec2::ZERO,
            impact_pas: 0.0,
            nb_acteurs_pas: 0,
        }
    }

    /// Construit un objet lourd coopératif (`masse = 8,0 > masse_solo_max`,
    /// `durete = 1,85`) impossible à déplacer ou fracturer par une seule créature :
    /// requiert ≥ 2 créatures poussant/percutant de concert (verrou physique Palier 4).
    pub fn lourd_cooperatif(id: Identifiant, position: Vec2, energie: Energie) -> Self {
        Self {
            id,
            position,
            vitesse: Vec2::ZERO,
            rayon: 1.75,
            masse: 8.0,
            durete: 1.85,
            integrite: 1.0,
            bloquant: true,
            energie_interne: energie,
            porteur: None,
            lie_a: None,
            ancre: false,
            energie_liaison: Energie::ZERO,
            impulsion_pas: Vec2::ZERO,
            impact_pas: 0.0,
            nb_acteurs_pas: 0,
        }
    }

    /// Énergie totale exacte contenue dans cet objet (interne + liaison).
    #[inline]
    pub fn energie_totale(&self) -> Energie {
        self.energie_interne + self.energie_liaison
    }
}

/// Repousse un corps hors des objets physiques bloquants libres (collision
/// disque–disque rigide, déterministe dans l'ordre du slice trié par `id`).
pub fn repousser_corps_des_objets(
    corps: &mut CorpsPhysique,
    objets: &[ObjetPhysique],
    ignore_id: Option<Identifiant>,
    restitution: f32,
) {
    for obj in objets {
        if !obj.bloquant || obj.porteur.is_some() || Some(obj.id) == ignore_id {
            continue;
        }
        let ecart = corps.position - obj.position;
        let r_somme = corps.rayon + obj.rayon;
        let d2 = ecart.norme_carre();
        if d2 >= r_somme * r_somme {
            continue;
        }
        let normale = if d2 > 1e-10 {
            ecart * (1.0 / d2.sqrt())
        } else {
            Vec2::new(1.0, 0.0)
        };
        corps.position = obj.position + normale * r_somme;
        let v_n = corps.vitesse.produit_scalaire(normale);
        if v_n < 0.0 {
            corps.vitesse -= normale * ((1.0 + restitution) * v_n);
        }
    }
}

/// Qualité d'abri thermique dans `[0 ; 1]` conférée par les objets ancrés/liés
/// autour de `position` (émergence d'abris sans règle de nid dédiée).
pub fn abri_thermique_objets(
    objets: &[ObjetPhysique],
    position: Vec2,
    cfg: &ConfigObjetsPhysiques,
) -> f32 {
    if !cfg.actif || cfg.rayon_abri_liaison <= 0.0 || objets.is_empty() {
        return 0.0;
    }
    let r = cfg.rayon_abri_liaison;
    let r2 = r * r;
    let mut cumul = 0.0f32;
    for obj in objets {
        if !obj.ancre || obj.porteur.is_some() || obj.energie_liaison <= Energie::ZERO {
            continue;
        }
        let d2 = (obj.position - position).norme_carre();
        if d2 <= r2 {
            let prox = 1.0 - (d2.sqrt() / r);
            // Un objet lié à un autre objet confère un abri plus solide.
            let bonus = if obj.lie_a.is_some() { 0.85 } else { 0.50 };
            cumul += prox * bonus;
        }
    }
    cumul.clamp(0.0, 1.0)
}

/// Calcule les `8` entrées neutres stéréo de la physique unifiée :
/// `[obj_phys_g, obj_phys_d, obj_lourd_g, obj_lourd_d, porte_obj, prop_masse, prop_durete, prop_energie]`.
///
/// Bris d'égalité strictement déterministe sur `id` croissant.
pub fn percevoir_objets_physiques(
    objets: &[ObjetPhysique],
    pos: Vec2,
    orientation: f32,
    objet_porte: Option<Identifiant>,
    cfg: &ConfigObjetsPhysiques,
) -> [f32; 8] {
    if !cfg.actif || cfg.portee_perception <= 0.0 {
        return [0.0; 8];
    }
    let portee = cfg.portee_perception;
    let r2_max = portee * portee;

    let mut best_leger: Option<(f32, Identifiant, &ObjetPhysique)> = None;
    let mut best_cible: Option<(f32, Identifiant, &ObjetPhysique)> = None;
    let mut porte_ref: Option<&ObjetPhysique> = None;

    for obj in objets {
        if Some(obj.id) == objet_porte {
            porte_ref = Some(obj);
            continue;
        }
        if obj.porteur.is_some() {
            continue;
        }
        let d2 = (obj.position - pos).norme_carre();
        if d2 > r2_max {
            continue;
        }
        let est_cible = obj.energie_interne > Energie::ZERO || obj.masse > cfg.masse_portage_max;
        if est_cible {
            let mieux = match best_cible {
                None => true,
                Some((bd2, bid, _)) => d2 < bd2 || (d2 == bd2 && obj.id < bid),
            };
            if mieux {
                best_cible = Some((d2, obj.id, obj));
            }
        } else if objet_porte.is_none() && !obj.ancre {
            let mieux = match best_leger {
                None => true,
                Some((bd2, bid, _)) => d2 < bd2 || (d2 == bd2 && obj.id < bid),
            };
            if mieux {
                best_leger = Some((d2, obj.id, obj));
            }
        }
    }

    let projeter_stereo = |d2: f32, p: Vec2| -> (f32, f32) {
        let d = d2.sqrt();
        let prox = (1.0 - d / portee).clamp(0.15, 1.0);
        let d_theta = (p.y - pos.y).atan2(p.x - pos.x) - orientation;
        let g = (d_theta - std::f32::consts::FRAC_PI_4).cos().max(0.0) * prox;
        let dr = (d_theta + std::f32::consts::FRAC_PI_4).cos().max(0.0) * prox;
        (g.clamp(0.0, 1.0), dr.clamp(0.0, 1.0))
    };

    let (lg, ld) = if let Some((d2, _, obj)) = best_leger {
        projeter_stereo(d2, obj.position)
    } else {
        (0.0, 0.0)
    };

    let (cg, cd, prop_m, prop_d, prop_e) = if let Some((d2, _, obj)) = best_cible {
        let (g, d) = projeter_stereo(d2, obj.position);
        let pm = (obj.masse / 10.0).clamp(0.0, 1.0);
        let pd = (obj.durete / 2.5 * obj.integrite).clamp(0.0, 1.0);
        let pe = (obj.energie_interne.en_unites() as f32 / 160.0).clamp(0.0, 1.0);
        (g, d, pm, pd, pe)
    } else if let Some(obj) = porte_ref {
        (0.0, 0.0, (obj.masse / 10.0).clamp(0.0, 1.0), 0.0, 0.0)
    } else {
        (0.0, 0.0, 0.0, 0.0, 0.0)
    };

    let porte = if objet_porte.is_some() { 1.0 } else { 0.0 };
    [lg, ld, cg, cd, porte, prop_m, prop_d, prop_e]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_par_defaut_est_inactive_et_valide() {
        let cfg = ConfigObjetsPhysiques::default();
        assert!(!cfg.actif);
        assert_eq!(cfg.entrees_supplementaires(), 0);
        assert_eq!(cfg.sorties_supplementaires(), 0);
        assert!(cfg.valider().is_ok());
    }

    #[test]
    fn objet_bloquant_repousse_un_corps_sans_chevauchement() {
        let obj = ObjetPhysique::lourd_cooperatif(1, Vec2::new(10.0, 10.0), Energie::ZERO);
        let mut corps = CorpsPhysique::new(Vec2::new(11.0, 10.0), 1.0, 1.0);
        corps.vitesse = Vec2::new(-4.0, 0.0);
        repousser_corps_des_objets(&mut corps, &[obj], None, 0.2);
        let dist = (corps.position - obj.position).norme();
        assert!(
            dist >= corps.rayon + obj.rayon - 1e-4,
            "corps doit être repoussé hors de l'objet (d={dist})"
        );
        assert!(corps.vitesse.x >= 0.0, "vitesse vers l'objet doit rebondir");
    }

    #[test]
    fn perception_stereo_distingue_objet_leger_a_gauche_et_lourd_a_droite() {
        let cfg = ConfigObjetsPhysiques {
            actif: true,
            ..Default::default()
        };
        let objets = vec![
            ObjetPhysique::leger(1, Vec2::new(16.0, 15.0)), // devant-gauche (+40°)
            ObjetPhysique::lourd_cooperatif(
                2,
                Vec2::new(16.0, 5.0), // devant-droite (−40°)
                Energie::depuis_unites(160.0),
            ),
        ];
        let v = percevoir_objets_physiques(&objets, Vec2::new(10.0, 10.0), 0.0, None, &cfg);
        assert!(
            v[0] > v[1],
            "objet léger à gauche : gauche {} > droite {}",
            v[0],
            v[1]
        );
        assert!(
            v[3] > v[2],
            "objet lourd à droite : droite {} > gauche {}",
            v[3],
            v[2]
        );
        assert!(
            v[5] > 0.7,
            "masse normalisée de l'objet lourd attendue > 0,7"
        );
        assert!(v[7] > 0.9, "énergie normalisée attendue > 0,9");
    }
}
