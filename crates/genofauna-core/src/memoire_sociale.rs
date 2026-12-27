//! Mémoire sociale associative et reconnaissance individuelle à courte portée
//! (étape 17b — brique physique neutre du **Palier 2**, `IG 2 000 – 2 999`).
//!
//! Principes stricts :
//! - **100 % opt-in** (`ConfigMemoireSociale::actif = false` par défaut →
//!   toutes les empreintes historiques des étapes 1 à 16 restent strictement
//!   inchangées et aucun tirage RNG supplémentaire n'est consommé) ;
//! - **Zéro comportement scripté** : la créature perçoit uniquement deux
//!   signaux continus neutres pour le voisin identifié le plus proche dans
//!   `portee_reconnaissance` (`ReputationProche ∈ [−1 ; +1]` et
//!   `FamiliariteProche ∈ [0 ; 1]`) ; l'évolution décide librement d'approcher
//!   un allié fiable, d'éviter un tricheur/agresseur ou d'émettre un signal ;
//! - **Zéro allocation par créature & déterminisme strict** : table associative
//!   de taille fixe (`CAPACITE_MEMOIRE_SOCIALE_MAX`), sans `HashMap`, avec bris
//!   d'égalité déterministe sur l'identifiant `Identifiant`.

use serde::{Deserialize, Serialize};

use crate::entites::Identifiant;
use crate::geometrie::Vec2;
use crate::grille::{EntreeCorps, GrillePlate};

/// Capacité maximale en dur de la table de mémoire sociale d'une créature
/// (tableau fixe contigu en cache L1, aucune allocation tas).
pub const CAPACITE_MEMOIRE_SOCIALE_MAX: usize = 16;

/// Paramètres de la mémoire sociale et de la reconnaissance individuelle
/// (section `[memoire_sociale]`, inactif par défaut).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigMemoireSociale {
    /// Active la mémoire sociale individuelle, les deux entrées neuronales
    /// (`ReputationProche`, `FamiliariteProche`) et la mutation du gène
    /// `Genome::memoire_sociale`. `false` par défaut.
    pub actif: bool,
    /// Nombre maximal d'individus mémorisés simultanément (`1..=16`).
    pub capacite: usize,
    /// Portée de reconnaissance individuelle (unités de monde).
    pub portee_reconnaissance: f32,
    /// Taux de déclin exponentiel de la mémoire sociale par seconde simulée.
    pub declin_par_s: f32,
    /// Gain de réputation positive par seconde lors d'une coexistence pacifique
    /// bénéfique avec un voisin allié.
    pub gain_interaction_positive: f32,
    /// Chute de réputation immédiate lors d'une morsure / agression reçue d'un
    /// individu identifié (apprentissage rapide d'un tricheur/agresseur).
    pub penalite_trahison: f32,
    /// Coût métabolique par seconde à pleine capacité génétique (`memoire_sociale = 1,0`).
    pub cout_memoire_sociale: f32,
    /// Probabilité de perturber `Genome::memoire_sociale` à la naissance.
    pub proba_perturber_memoire: f32,
    /// Écart-type gaussien de perturbation de `Genome::memoire_sociale`.
    pub ecart_type_memoire: f32,
    /// Active le dilemme écologique de kleptoparasitisme (vol de poche au contact,
    /// témoins de pillage de nid et de morsure) entre individus morphologiquement
    /// identiques (étape 17b-bis, `false` par défaut).
    pub kleptoparasitisme_actif: bool,
    /// Fraction maximale de `energie_transportee` dérobée lors d'un vol de poche
    /// au contact (`[0 ; 1]`, conservation exacte `Energie(i64)`).
    pub part_vol_poche: f32,
    /// Réduction maximale du coût métabolique près d'un allié familier fiable
    /// (`ReputationProche > 0,25` et `FamiliariteProche > 0,20`, vigilance /
    /// thermorégulation sociale partagée, `0,0` par défaut).
    pub reduction_cout_allie_fiable: f32,
    /// Surcoût métabolique maximal de stress agonistique à proximité d'un
    /// tricheur/agresseur reconnu (`ReputationProche < −0,25`, `0,0` par défaut).
    pub surcout_stress_tricheur: f32,
    /// Active la perception stéréo bilatérale de réputation (`ReputationGauche`,
    /// `ReputationDroite` ∈ `[−1 ; +1]`, étape 17b-stereo ; `false` par défaut
    /// afin de préserver intactes toutes les empreintes antérieures).
    pub perception_stereo: bool,
}

impl Default for ConfigMemoireSociale {
    fn default() -> Self {
        Self {
            actif: false,
            capacite: 12,
            portee_reconnaissance: 22.0,
            declin_par_s: 0.006,
            gain_interaction_positive: 0.35,
            penalite_trahison: 0.85,
            cout_memoire_sociale: 0.04,
            proba_perturber_memoire: 0.12,
            ecart_type_memoire: 0.10,
            kleptoparasitisme_actif: false,
            part_vol_poche: 0.45,
            reduction_cout_allie_fiable: 0.0,
            surcout_stress_tricheur: 0.0,
            perception_stereo: false,
        }
    }
}

impl ConfigMemoireSociale {
    /// Vérifie la cohérence des paramètres de `[memoire_sociale]`.
    pub fn valider(&self) -> Result<(), String> {
        if self.capacite == 0 || self.capacite > CAPACITE_MEMOIRE_SOCIALE_MAX {
            return Err(format!(
                "memoire_sociale.capacite doit être dans 1..={CAPACITE_MEMOIRE_SOCIALE_MAX} ({})",
                self.capacite
            ));
        }
        for (nom, val) in [
            (
                "memoire_sociale.portee_reconnaissance",
                self.portee_reconnaissance,
            ),
            ("memoire_sociale.declin_par_s", self.declin_par_s),
            (
                "memoire_sociale.gain_interaction_positive",
                self.gain_interaction_positive,
            ),
            ("memoire_sociale.penalite_trahison", self.penalite_trahison),
            (
                "memoire_sociale.cout_memoire_sociale",
                self.cout_memoire_sociale,
            ),
            (
                "memoire_sociale.ecart_type_memoire",
                self.ecart_type_memoire,
            ),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 ({val})"));
            }
        }
        if !self.proba_perturber_memoire.is_finite()
            || !(0.0..=1.0).contains(&self.proba_perturber_memoire)
        {
            return Err(
                "memoire_sociale.proba_perturber_memoire doit être dans [0 ; 1]".to_string(),
            );
        }
        if !self.part_vol_poche.is_finite() || !(0.0..=1.0).contains(&self.part_vol_poche) {
            return Err("memoire_sociale.part_vol_poche doit être dans [0 ; 1]".to_string());
        }
        if !self.reduction_cout_allie_fiable.is_finite()
            || !(0.0..=0.5).contains(&self.reduction_cout_allie_fiable)
        {
            return Err(
                "memoire_sociale.reduction_cout_allie_fiable doit être dans [0 ; 0,5]".to_string(),
            );
        }
        if !self.surcout_stress_tricheur.is_finite()
            || !(0.0..=1.0).contains(&self.surcout_stress_tricheur)
        {
            return Err(
                "memoire_sociale.surcout_stress_tricheur doit être dans [0 ; 1]".to_string(),
            );
        }
        Ok(())
    }

    /// Nombre d'entrées neuronales ajoutées au cerveau (`2` si actif seul, `4`
    /// si `actif && perception_stereo`, `0` sinon).
    #[inline]
    pub fn entrees_supplementaires(&self) -> usize {
        if !self.actif {
            0
        } else if self.perception_stereo {
            4
        } else {
            2
        }
    }
}

/// Une entrée de mémoire associative concernant un individu précis.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EntreeSociale {
    /// Identifiant unique de l'individu mémorisé (`0` = emplacement libre).
    pub id_autre: Identifiant,
    /// Réputation associée dans `[−1 ; +1]` (`> 0` allié fiable, `< 0` agresseur/tricheur).
    pub reputation: f32,
    /// Familiarité cumulée dans `[0 ; 1]` (`0` = inconnu, `1` = très familier).
    pub familiarite: f32,
}

/// Table associative fixe des relations individuelles mémorisées par une créature.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MemoireSociale {
    entrees: [EntreeSociale; CAPACITE_MEMOIRE_SOCIALE_MAX],
}

impl MemoireSociale {
    /// Crée une mémoire sociale vierge (à la naissance).
    pub fn nouvelle() -> Self {
        Self::default()
    }

    /// Renvoie la tranche brute des emplacements (pour empreinte et inspection).
    #[inline]
    pub fn entrees(&self) -> &[EntreeSociale; CAPACITE_MEMOIRE_SOCIALE_MAX] {
        &self.entrees
    }

    /// Recherche `(reputation, familiarite)` pour l'individu `id_autre`.
    /// Renvoie `(0.0, 0.0)` si cet individu est inconnu.
    #[inline]
    pub fn consulter(&self, id_autre: Identifiant) -> (f32, f32) {
        if id_autre == 0 {
            return (0.0, 0.0);
        }
        for e in &self.entrees {
            if e.id_autre == id_autre {
                return (e.reputation, e.familiarite);
            }
        }
        (0.0, 0.0)
    }

    /// Enregistre une expérience vécue avec `id_autre` : ajuste sa réputation
    /// (`delta_rep`) et augmente sa familiarité (`delta_fam`) dans la limite
    /// de `capacite` individus mémorisés.
    ///
    /// Si la table est pleine, remplace l'entrée la moins familière (bris
    /// d'égalité déterministe sur `id_autre` croissant).
    pub fn enregistrer_interaction(
        &mut self,
        id_autre: Identifiant,
        delta_rep: f32,
        delta_fam: f32,
        capacite: usize,
    ) {
        if id_autre == 0 || (delta_rep == 0.0 && delta_fam <= 0.0) {
            return;
        }
        let cap = capacite.clamp(1, CAPACITE_MEMOIRE_SOCIALE_MAX);
        // 1. Individu déjà connu : mise à jour sur place.
        for e in &mut self.entrees[..cap] {
            if e.id_autre == id_autre {
                e.reputation = (e.reputation + delta_rep).clamp(-1.0, 1.0);
                e.familiarite = (e.familiarite + delta_fam.max(0.0)).clamp(0.0, 1.0);
                return;
            }
        }
        // 2. Emplacement libre : insertion directe.
        for e in &mut self.entrees[..cap] {
            if e.id_autre == 0 {
                e.id_autre = id_autre;
                e.reputation = delta_rep.clamp(-1.0, 1.0);
                e.familiarite = delta_fam.clamp(0.0, 1.0);
                return;
            }
        }
        // 3. Table pleine : éviction déterministe de la plus faible familiarité.
        let mut idx_evict = 0usize;
        for i in 1..cap {
            let a = &self.entrees[i];
            let b = &self.entrees[idx_evict];
            if a.familiarite < b.familiarite
                || (a.familiarite == b.familiarite && a.id_autre < b.id_autre)
            {
                idx_evict = i;
            }
        }
        self.entrees[idx_evict] = EntreeSociale {
            id_autre,
            reputation: delta_rep.clamp(-1.0, 1.0),
            familiarite: delta_fam.clamp(0.0, 1.0),
        };
    }

    /// Applique un déclin exponentiel (`facteur ∈ [0 ; 1]`) à toutes les
    /// entrées ; libère celles dont la familiarité tombe sous `1e-3`.
    pub fn decliner(&mut self, facteur: f32) {
        let f = facteur.clamp(0.0, 1.0);
        for e in &mut self.entrees {
            if e.id_autre == 0 {
                continue;
            }
            e.reputation *= f;
            e.familiarite *= f;
            if e.familiarite < 1e-3 && e.reputation.abs() < 1e-3 {
                *e = EntreeSociale::default();
            }
        }
    }

    /// Nombre d'individus actuellement mémorisés.
    pub fn nombre_connus(&self) -> usize {
        self.entrees.iter().filter(|e| e.id_autre != 0).count()
    }

    /// Moyenne de `|reputation|` sur les individus mémorisés (télémétrie passive).
    pub fn intensite_reputation_moyenne(&self) -> f32 {
        let mut s = 0.0f32;
        let mut n = 0usize;
        for e in &self.entrees {
            if e.id_autre != 0 {
                s += e.reputation.abs();
                n += 1;
            }
        }
        if n == 0 { 0.0 } else { s / n as f32 }
    }
}

/// Perçoit `(reputation_proche, familiarite_proche)` pour l'individu voisin le
/// plus proche dans `cfg.portee_reconnaissance` (pondéré par la proximité
/// `1 − d / portee`).
///
/// S'il y a plusieurs voisins à portée, on sélectionne le voisin **le plus
/// proche** (bris d'égalité déterministe sur `id` croissant) et on lit sa fiche
/// dans `memoire` (`(0, 0)` s'il est inconnu).
pub(crate) fn percevoir_memoire_sociale_grille(
    grille_corps: &GrillePlate<EntreeCorps>,
    memoire: &MemoireSociale,
    mon_id: Identifiant,
    pos: Vec2,
    cfg: &ConfigMemoireSociale,
) -> (f32, f32) {
    if !cfg.actif || cfg.portee_reconnaissance <= 0.0 || grille_corps.est_vide() {
        return (0.0, 0.0);
    }
    let portee = cfg.portee_reconnaissance;
    let portee_carre = portee * portee;
    let min = Vec2::new(pos.x - portee, pos.y - portee);
    let max = Vec2::new(pos.x + portee, pos.y + portee);

    let mut best_d2 = portee_carre;
    let mut best_id: Identifiant = 0;

    grille_corps.parcourir_boite(min, max, |entree| {
        if entree.rang == u32::MAX || entree.id == mon_id {
            return;
        }
        let d2 = (entree.position - pos).norme_carre();
        if d2 < best_d2 || (d2 == best_d2 && best_id != 0 && entree.id < best_id) {
            best_d2 = d2;
            best_id = entree.id;
        }
    });

    if best_id == 0 {
        return (0.0, 0.0);
    }
    let (rep, fam) = memoire.consulter(best_id);
    if rep == 0.0 && fam == 0.0 {
        return (0.0, 0.0);
    }
    let prox = (1.0 - best_d2.sqrt() / portee).clamp(0.0, 1.0);
    ((rep * prox).clamp(-1.0, 1.0), (fam * prox).clamp(0.0, 1.0))
}

/// Perception sociale stéréo bilatérale (étape 17b-stereo) : renvoie
/// `(rep_proche, fam_proche, rep_gauche, rep_droite)` où `rep_gauche` et
/// `rep_droite ∈ [−1 ; +1]` projettent la réputation des voisins connus sur
/// deux capteurs hémisphériques à `±45°` (analogue aux oreilles stéréo 14e).
///
/// Un simple câblage croisé à 2 câbles (`ReputationGauche → MotD`,
/// `ReputationDroite → MotG`) suffit alors à approcher un allié (`+`) et fuir
/// un tricheur (`−`) sans avoir à franchir de barrière XOR.
#[allow(clippy::too_many_arguments)]
pub(crate) fn percevoir_memoire_sociale_stereo_grille(
    grille_corps: &GrillePlate<EntreeCorps>,
    memoire: &MemoireSociale,
    mon_id: Identifiant,
    pos: Vec2,
    sin_ori: f32,
    cos_ori: f32,
    cfg: &ConfigMemoireSociale,
) -> (f32, f32, f32, f32) {
    if !cfg.actif || cfg.portee_reconnaissance <= 0.0 || grille_corps.est_vide() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    const C45: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let portee = cfg.portee_reconnaissance;
    let portee_carre = portee * portee;
    let min = Vec2::new(pos.x - portee, pos.y - portee);
    let max = Vec2::new(pos.x + portee, pos.y + portee);

    let mut best_d2 = portee_carre;
    let mut best_id: Identifiant = 0;
    let mut rep_g = 0.0f32;
    let mut rep_d = 0.0f32;
    let mut id_g = Identifiant::MAX;
    let mut id_d = Identifiant::MAX;

    grille_corps.parcourir_boite(min, max, |entree| {
        if entree.rang == u32::MAX || entree.id == mon_id {
            return;
        }
        let d = entree.position - pos;
        let d2 = d.norme_carre();
        if d2 >= portee_carre {
            return;
        }
        if d2 < best_d2 || (d2 == best_d2 && best_id != 0 && entree.id < best_id) {
            best_d2 = d2;
            best_id = entree.id;
        }
        let (r, _) = memoire.consulter(entree.id);
        if r == 0.0 || d2 < 1e-6 {
            return;
        }
        let dist = d2.sqrt();
        let inv_d = 1.0 / dist;
        let prox = (1.0 - dist / portee).clamp(0.0, 1.0);
        // Repère local : +x devant, +y gauche.
        let nx = (d.x * cos_ori + d.y * sin_ori) * inv_d;
        let ny = (-d.x * sin_ori + d.y * cos_ori) * inv_d;
        let align_g = (nx * C45 + ny * C45).max(0.0);
        let align_d = (nx * C45 - ny * C45).max(0.0);
        let vg = r * prox * align_g;
        let vd = r * prox * align_d;
        if vg.abs() > rep_g.abs() || (vg.abs() == rep_g.abs() && entree.id < id_g) {
            rep_g = vg;
            id_g = entree.id;
        }
        if vd.abs() > rep_d.abs() || (vd.abs() == rep_d.abs() && entree.id < id_d) {
            rep_d = vd;
            id_d = entree.id;
        }
    });

    let (rep_p, fam_p) = if best_id == 0 {
        (0.0, 0.0)
    } else {
        let (rep, fam) = memoire.consulter(best_id);
        if rep == 0.0 && fam == 0.0 {
            (0.0, 0.0)
        } else {
            let prox = (1.0 - best_d2.sqrt() / portee).clamp(0.0, 1.0);
            ((rep * prox).clamp(-1.0, 1.0), (fam * prox).clamp(0.0, 1.0))
        }
    };
    (rep_p, fam_p, rep_g.clamp(-1.0, 1.0), rep_d.clamp(-1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let cfg = ConfigMemoireSociale::default();
        assert!(!cfg.actif);
        assert_eq!(cfg.entrees_supplementaires(), 0);
        assert!(cfg.valider().is_ok());

        let actif = ConfigMemoireSociale { actif: true, ..cfg };
        assert_eq!(actif.entrees_supplementaires(), 2);
        assert!(actif.valider().is_ok());
    }

    #[test]
    fn distingue_allie_fiable_tricheur_et_inconnu() {
        let mut mem = MemoireSociale::nouvelle();
        mem.enregistrer_interaction(10, 0.75, 0.8, 8);
        mem.enregistrer_interaction(20, -0.90, 0.9, 8);

        let (r_allie, f_allie) = mem.consulter(10);
        let (r_tricheur, f_tricheur) = mem.consulter(20);
        let (r_inconnu, f_inconnu) = mem.consulter(30);

        assert!(r_allie > 0.7 && f_allie >= 0.8);
        assert!(r_tricheur < -0.8 && f_tricheur >= 0.9);
        assert_eq!((r_inconnu, f_inconnu), (0.0, 0.0));
        assert_eq!(mem.nombre_connus(), 2);
    }

    #[test]
    fn eviction_deterministe_et_declin() {
        let mut mem = MemoireSociale::nouvelle();
        mem.enregistrer_interaction(1, 0.5, 0.9, 2);
        mem.enregistrer_interaction(2, -0.5, 0.2, 2);
        // Table pleine (cap = 2) : l'individu 2 (fam 0.2) est remplacé par 3.
        mem.enregistrer_interaction(3, 0.8, 0.6, 2);
        assert_eq!(mem.consulter(2), (0.0, 0.0));
        assert!(mem.consulter(1).0 > 0.4);
        assert!(mem.consulter(3).0 > 0.7);

        // Déclin jusqu'à oubli propre.
        for _ in 0..40 {
            mem.decliner(0.8);
        }
        assert_eq!(mem.nombre_connus(), 0);
    }

    #[test]
    fn perception_grille_lit_voisin_le_plus_proche() {
        let cfg = ConfigMemoireSociale {
            actif: true,
            portee_reconnaissance: 20.0,
            ..ConfigMemoireSociale::default()
        };
        let mut mem = MemoireSociale::nouvelle();
        mem.enregistrer_interaction(2, 0.8, 1.0, 8);
        mem.enregistrer_interaction(3, -0.9, 1.0, 8);

        let mut grille = GrillePlate::new(100.0, 100.0, 8.0);
        let corps = [
            EntreeCorps {
                id: 1,
                position: Vec2::new(50.0, 50.0),
                rayon: 1.0,
                rang: 0,
            },
            EntreeCorps {
                id: 2,
                position: Vec2::new(54.0, 50.0),
                rayon: 1.0,
                rang: 1,
            },
            EntreeCorps {
                id: 3,
                position: Vec2::new(62.0, 50.0),
                rayon: 1.0,
                rang: 2,
            },
        ];
        grille.reconstruire(1.0, corps.iter().copied().map(|e| (e.position, e)));

        // Le voisin le plus proche est #2 (allié fiable, d = 4 → prox = 0,8).
        let (rep, fam) =
            percevoir_memoire_sociale_grille(&grille, &mem, 1, Vec2::new(50.0, 50.0), &cfg);
        assert!((rep - 0.64).abs() < 1e-4, "rep={rep}");
        assert!((fam - 0.80).abs() < 1e-4, "fam={fam}");
    }

    #[test]
    fn perception_stereo_separe_allie_gauche_et_tricheur_droite() {
        let cfg = ConfigMemoireSociale {
            actif: true,
            perception_stereo: true,
            portee_reconnaissance: 20.0,
            ..ConfigMemoireSociale::default()
        };
        assert_eq!(cfg.entrees_supplementaires(), 4);
        let mut mem = MemoireSociale::nouvelle();
        mem.enregistrer_interaction(2, 0.8, 1.0, 8); // allié à gauche (+x, +y)
        mem.enregistrer_interaction(3, -0.9, 1.0, 8); // tricheur à droite (+x, -y)

        let mut grille = GrillePlate::new(100.0, 100.0, 8.0);
        let corps = [
            EntreeCorps {
                id: 1,
                position: Vec2::new(50.0, 50.0),
                rayon: 1.0,
                rang: 0,
            },
            EntreeCorps {
                id: 2,
                position: Vec2::new(54.0, 54.0),
                rayon: 1.0,
                rang: 1,
            },
            EntreeCorps {
                id: 3,
                position: Vec2::new(54.0, 46.0),
                rayon: 1.0,
                rang: 2,
            },
        ];
        grille.reconstruire(1.0, corps.iter().copied().map(|e| (e.position, e)));

        let (_, _, rg, rd) = percevoir_memoire_sociale_stereo_grille(
            &grille,
            &mem,
            1,
            Vec2::new(50.0, 50.0),
            0.0,
            1.0,
            &cfg,
        );
        assert!(rg > 0.5, "allié à gauche doit donner rep_g > 0,5 ({rg})");
        assert!(
            rd < -0.5,
            "tricheur à droite doit donner rep_d < -0,5 ({rd})"
        );
    }
}
