//! Communication multi-canaux, proto-langage émergent et transmission
//! culturelle (étape 13).
//!
//! Module 100 % pur et déterministe :
//! - `ConfigCulture` est **inactif par défaut** (`actif = false`), afin que
//!   toutes les empreintes historiques des étapes 1 à 12 restent strictement
//!   inchangées ;
//! - **Signaux multi-canaux non scriptés** : deux sorties continues
//!   supplémentaires (`SignalA`, `SignalB` ∈ `[0 ; 1]`, en plus de `Cri`) et
//!   trois entrées internes (`EcouteA`, `EcouteB`, `CapSignal` ∈ `[−1 ; +1]`),
//!   soumises à un coût métabolique honnête (`cout_signal`). Aucun sens n'est
//!   codé en dur : l'évolution associe librement les canaux aux contextes
//!   (alarme sol/air, ressource riche, ralliement, défense de nid) ;
//! - **Transmission culturelle & imitation** : un apprenant (notamment un
//!   juvénile) proche d'un mentor allié performant adapte ses poids moteurs et
//!   vocaux par règle delta locale et acquiert une fraction de la mémoire
//!   gustative `DeltaNet` du mentor sans avoir à goûter lui-même les toxines ;
//! - **Preuve mathématique du proto-langage** : mesure passive (lecture seule)
//!   de l'**Information Mutuelle de Shannon** (en bits) entre signaux émis et
//!   contexte écologique `I(Signal ; Contexte)`, ainsi qu'entre signaux reçus
//!   et réaction comportementale `I(Écoute ; Action)`.

use serde::{Deserialize, Serialize};

use crate::entites::Identifiant;
use crate::genome::Classe;
use crate::geometrie::Vec2;
use crate::grille::{EntreeCorps, GrillePlate};

/// Nombre de bandes de fréquence du spectre vocal continu stéréo (V2.4 — étape 18d).
pub const NB_BANDES_VOCALES: usize = 3;

/// Seuil au-dessus duquel un canal vocal (`SignalA` ou `SignalB`) est considéré
/// actif pour la transmission directionnelle et la télémétrie d'information mutuelle.
pub const SEUIL_SIGNAL_VOCAL: f32 = 0.25;

/// Paramètres de la communication multi-canaux et de la culture (section `[culture]`).
///
/// Inactif par défaut (`actif = false`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigCulture {
    /// Active les 2 canaux vocaux supplémentaires (`SignalA`, `SignalB`), les 3
    /// entrées (`EcouteA`, `EcouteB`, `CapSignal`), l'imitation culturelle et
    /// la mesure d'information mutuelle du proto-langage.
    pub actif: bool,
    /// Active l'audition stéréo bilatérale (étape 14e, 100 % physique et
    /// agnostique) : ajoute 4 entrées d'oreilles gauche/droite par canal
    /// (`EcouteAGauche`, `EcouteADroite`, `EcouteBGauche`, `EcouteBDroite`)
    /// en plus de `EcouteA`/`EcouteB`/`CapSignal`. `false` par défaut
    /// (empreintes historiques `1–14d` inchangées).
    #[serde(default)]
    pub audition_stereo: bool,

    // --- 1. Communication multi-canaux ---
    /// Portée de réception des signaux `SignalA` et `SignalB` (unités de monde).
    pub portee_signal: f32,
    /// Coût métabolique par seconde à pleine intensité d'un canal vocal (`signal = 1,0`).
    pub cout_signal: f32,

    // --- 2. Imitation comportementale & transmission culturelle ---
    /// Rayon (u) dans lequel un apprenant observe et imite un mentor allié.
    pub rayon_imitation: f32,
    /// Vitesse d'imitation des poids de sortie du cerveau vers les actions du
    /// mentor (par seconde, modulée par `plasticite_hebb`).
    pub taux_imitation: f32,
    /// Fraction de la mémoire associative `DeltaNet` du mentor transmise par
    /// seconde d'observation culturelle (`[0 ; 1]`).
    pub taux_transmission_delta: f32,
    /// Bonus multiplicatif de vitesse d'imitation pour les juvéniles (`en_croissance`),
    /// modélisant la période sensible d'apprentissage parental.
    pub bonus_imitation_juvenile: f32,

    // --- 3. Spectre vocal continu 3 bandes stéréo & observation comportementale (V2.4 — 18d) ---
    /// Active le spectre vocal continu sur 3 bandes stéréo (`VocalBande0..2` en sortie,
    /// `6` entrées stéréo gauche/droite). Strictement opt-in (`false` par défaut).
    pub spectre_vocal_actif: bool,
    /// Coût métabolique quadratique par seconde à pleine intensité d'une bande vocale.
    pub cout_spectre_vocal: f32,
    /// Active les `4` entrées neutres d'observation comportementale du voisin proche
    /// (`ObsActionPortage`, `ObsActionImpulsion`, `ObsActionVocale`, `ObsIssueValence`).
    /// Strictement opt-in (`false` par défaut → empreintes 1–18c intactes).
    pub observation_comportementale: bool,
}

impl Default for ConfigCulture {
    fn default() -> Self {
        Self {
            actif: false,
            audition_stereo: false,
            portee_signal: 45.0,
            cout_signal: 0.08,
            rayon_imitation: 14.0,
            taux_imitation: 0.025,
            taux_transmission_delta: 0.25,
            bonus_imitation_juvenile: 2.0,
            spectre_vocal_actif: false,
            cout_spectre_vocal: 0.03,
            observation_comportementale: false,
        }
    }
}

impl ConfigCulture {
    /// Vérifie la cohérence des paramètres de `[culture]`.
    pub fn valider(&self) -> Result<(), String> {
        for (nom, val) in [
            ("culture.portee_signal", self.portee_signal),
            ("culture.cout_signal", self.cout_signal),
            ("culture.rayon_imitation", self.rayon_imitation),
            ("culture.taux_imitation", self.taux_imitation),
            (
                "culture.bonus_imitation_juvenile",
                self.bonus_imitation_juvenile,
            ),
            ("culture.cout_spectre_vocal", self.cout_spectre_vocal),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 ({val})"));
            }
        }
        if !self.taux_transmission_delta.is_finite()
            || !(0.0..=1.0).contains(&self.taux_transmission_delta)
        {
            return Err("culture.taux_transmission_delta doit être dans [0 ; 1]".to_string());
        }
        Ok(())
    }

    /// Entrées internes supplémentaires ajoutées au cerveau :
    /// - `0` si inactif ;
    /// - `3` si actif (`EcouteA`, `EcouteB`, `CapSignal`) ;
    /// - `+4` si `audition_stereo = true` ;
    /// - `+6` si `spectre_vocal_actif = true` (`3` bandes stéréo, V2.4) ;
    /// - `+4` si `observation_comportementale = true` (V2.4).
    #[inline]
    pub fn entrees_supplementaires(&self) -> usize {
        if !self.actif {
            0
        } else {
            (if self.audition_stereo { 7 } else { 3 })
                + if self.spectre_vocal_actif { 6 } else { 0 }
                + if self.observation_comportementale {
                    4
                } else {
                    0
                }
        }
    }

    /// Sorties supplémentaires ajoutées au cerveau (`2` pour `SignalA`/`SignalB`,
    /// `+3` si `spectre_vocal_actif` pour `VocalBande0..2` ; `0` si inactif).
    #[inline]
    pub fn sorties_supplementaires(&self) -> usize {
        if !self.actif {
            0
        } else {
            2 + if self.spectre_vocal_actif {
                NB_BANDES_VOCALES
            } else {
                0
            }
        }
    }
}

/// Instantané léger d'un émetteur vocal actif au pas courant (construit une fois
/// par pas, lu en parallèle par toutes les créatures).
#[derive(Debug, Clone, Copy)]
pub struct EmetteurSignal {
    pub id: Identifiant,
    pub position: Vec2,
    pub signal_a: f32,
    pub signal_b: f32,
    /// Émission continue sur 3 bandes de fréquence (V2.4 — étape 18d ; `[0; 3]` sinon).
    pub bandes_vocales: [f32; NB_BANDES_VOCALES],
    pub espece_id: u32,
    pub classe: Classe,
}

/// Instantané léger de l'action physique visible et de l'issue énergétique d'un
/// voisin (V2.4 — étape 18d : observation comportementale neutre pour le Palier 5).
#[derive(Debug, Clone, Copy, Default)]
pub struct ActionObservable {
    pub portage: f32,
    pub impulsion: f32,
    pub vocale: f32,
    pub valence: f32,
}

/// Perçoit le spectre vocal continu stéréo (`[b0_g, b0_d, b1_g, b1_d, b2_g, b2_d]`)
/// émis par les alliés dans `cfg.portee_signal` (V2.4 — étape 18d).
#[allow(clippy::too_many_arguments)]
pub(crate) fn percevoir_spectre_vocal_stereo_grille(
    grille: &GrillePlate<EmetteurSignal>,
    mon_id: Identifiant,
    pos: Vec2,
    sin_o: f32,
    cos_o: f32,
    espece_id: u32,
    classe: Classe,
    cfg: &ConfigCulture,
) -> [f32; 6] {
    if !cfg.actif || !cfg.spectre_vocal_actif || cfg.portee_signal <= 0.0 || grille.est_vide() {
        return [0.0; 6];
    }
    let portee = cfg.portee_signal;
    let portee_carre = portee * portee;
    let min = Vec2::new(pos.x - portee, pos.y - portee);
    let max = Vec2::new(pos.x + portee, pos.y + portee);
    let mut out = [0.0f32; 6];

    grille.parcourir_boite(min, max, |em| {
        if em.id == mon_id {
            return;
        }
        let allie = if espece_id > 0 && em.espece_id > 0 {
            espece_id == em.espece_id
        } else {
            classe == em.classe
        };
        if !allie {
            return;
        }
        let d = em.position - pos;
        let d2 = d.norme_carre();
        if d2 >= portee_carre || d2 < 1e-6 {
            return;
        }
        let dist = d2.sqrt();
        let atten = 1.0 - dist / portee;
        let sin_rel = ((d.y * cos_o - d.x * sin_o) / dist).clamp(-1.0, 1.0);
        let gain_g = 0.5 * (1.0 + sin_rel);
        let gain_d = 0.5 * (1.0 - sin_rel);
        for k in 0..NB_BANDES_VOCALES {
            let v = em.bandes_vocales[k] * atten;
            let vg = v * gain_g;
            let vd = v * gain_d;
            if vg > out[2 * k] {
                out[2 * k] = vg;
            }
            if vd > out[2 * k + 1] {
                out[2 * k + 1] = vd;
            }
        }
    });
    for v in &mut out {
        *v = v.clamp(0.0, 1.0);
    }
    out
}

/// Perçoit de façon neutre l'action physique visible et la valence du voisin le
/// plus proche dans `cfg.rayon_imitation` (V2.4 — étape 18d).
/// Bris d'égalité strictement déterministe sur l'identifiant croissant.
pub(crate) fn percevoir_observation_comportementale(
    mon_id: Identifiant,
    pos: Vec2,
    grille_corps: &GrillePlate<EntreeCorps>,
    actions_par_rang: &[ActionObservable],
    cfg: &ConfigCulture,
) -> [f32; 4] {
    if !cfg.actif || !cfg.observation_comportementale || cfg.rayon_imitation <= 0.0 {
        return [0.0; 4];
    }
    let portee = cfg.rayon_imitation;
    let r2_max = portee * portee;
    let min = Vec2::new(pos.x - portee, pos.y - portee);
    let max = Vec2::new(pos.x + portee, pos.y + portee);
    let mut best_d2 = r2_max;
    let mut best_id = Identifiant::MAX;
    let mut best_rang: Option<usize> = None;

    grille_corps.parcourir_boite(min, max, |e| {
        if e.id == mon_id || e.rang == u32::MAX {
            return;
        }
        let d2 = (e.position - pos).norme_carre();
        if d2 < best_d2 || (d2 == best_d2 && e.id < best_id) {
            best_d2 = d2;
            best_id = e.id;
            best_rang = Some(e.rang as usize);
        }
    });

    if let Some(r) = best_rang
        && let Some(a) = actions_par_rang.get(r)
    {
        [
            a.portage.clamp(0.0, 1.0),
            a.impulsion.clamp(0.0, 1.0),
            a.vocale.clamp(0.0, 1.0),
            a.valence.clamp(-1.0, 1.0),
        ]
    } else {
        [0.0; 4]
    }
}

/// Perçoit les signaux multi-canaux alliés les plus forts dans `cfg.portee_signal`.
///
/// Renvoie `(ecoute_a, ecoute_b, cap_signal)` :
/// - `ecoute_a`, `ecoute_b ∈ [0 ; 1]` : intensité atténuée par la distance ;
/// - `cap_signal ∈ [−1 ; +1]` : sinus de l'angle relatif vers l'émetteur allié
///   dominant (`> 0` à gauche, `< 0` à droite).
pub fn percevoir_signaux_allies(
    emetteurs: &[EmetteurSignal],
    mon_id: Identifiant,
    pos: Vec2,
    orientation: f32,
    espece_id: u32,
    classe: Classe,
    cfg: &ConfigCulture,
) -> (f32, f32, f32) {
    if !cfg.actif || cfg.portee_signal <= 0.0 || emetteurs.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let portee = cfg.portee_signal;
    let portee_carre = portee * portee;

    let mut max_a = 0.0f32;
    let mut max_b = 0.0f32;
    let mut max_dom = 0.0f32;
    let mut pos_dom = Vec2::ZERO;

    for em in emetteurs {
        if em.id == mon_id {
            continue;
        }
        // Un signal est compris prioritairement par la même espèce (ou même classe si spéciation inactive).
        let allie = if espece_id > 0 && em.espece_id > 0 {
            espece_id == em.espece_id
        } else {
            classe == em.classe
        };
        if !allie {
            continue;
        }
        let d = em.position - pos;
        let d2 = d.norme_carre();
        if d2 >= portee_carre || d2 < 1e-6 {
            continue;
        }
        let atten = 1.0 - d2.sqrt() / portee;
        let va = em.signal_a * atten;
        let vb = em.signal_b * atten;
        if va > max_a {
            max_a = va;
        }
        if vb > max_b {
            max_b = vb;
        }
        let dom = va.max(vb);
        if dom > max_dom {
            max_dom = dom;
            pos_dom = em.position;
        }
    }

    let cap = if max_dom > 1e-4 {
        let dx = pos_dom.x - pos.x;
        let dy = pos_dom.y - pos.y;
        let angle_rel = (dy.atan2(dx) - orientation).sin();
        (angle_rel * max_dom.clamp(0.25, 1.0)).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    (max_a.clamp(0.0, 1.0), max_b.clamp(0.0, 1.0), cap)
}

/// Comme [`percevoir_signaux_allies`], avec en plus l'audition stéréo bilatérale
/// par canal (étape 14e, différence de niveau interaurale physique) :
/// renvoie `(ea, eb, cap, ea_gauche, ea_droite, eb_gauche, eb_droite)` dans
/// `[0 ; 1]` (et `cap ∈ [−1 ; +1]`).
///
/// Pour un émetteur à l'angle relatif `Δθ` (`sin(Δθ) > 0` à gauche, `< 0` à
/// droite), l'oreille gauche reçoit `0,5 × (1 + sin(Δθ))` et l'oreille droite
/// `0,5 × (1 − sin(Δθ))`, exactement comme deux oreilles physiques.
pub fn percevoir_signaux_stereo(
    emetteurs: &[EmetteurSignal],
    mon_id: Identifiant,
    pos: Vec2,
    orientation: f32,
    espece_id: u32,
    classe: Classe,
    cfg: &ConfigCulture,
) -> (f32, f32, f32, f32, f32, f32, f32) {
    if !cfg.actif || cfg.portee_signal <= 0.0 || emetteurs.is_empty() {
        return (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    }
    let portee = cfg.portee_signal;
    let portee_carre = portee * portee;
    let (sin_o, cos_o) = orientation.sin_cos();

    let mut max_a = 0.0f32;
    let mut max_b = 0.0f32;
    let mut max_a_g = 0.0f32;
    let mut max_a_d = 0.0f32;
    let mut max_b_g = 0.0f32;
    let mut max_b_d = 0.0f32;
    let mut max_dom = 0.0f32;
    let mut pos_dom = Vec2::ZERO;

    for em in emetteurs {
        if em.id == mon_id {
            continue;
        }
        let allie = if espece_id > 0 && em.espece_id > 0 {
            espece_id == em.espece_id
        } else {
            classe == em.classe
        };
        if !allie {
            continue;
        }
        let d = em.position - pos;
        let d2 = d.norme_carre();
        if d2 >= portee_carre || d2 < 1e-6 {
            continue;
        }
        let dist = d2.sqrt();
        let atten = 1.0 - dist / portee;
        let va = em.signal_a * atten;
        let vb = em.signal_b * atten;
        // Identité trigonométrique exacte : sin(atan2(dy, dx) - orientation).
        let sin_rel = ((d.y * cos_o - d.x * sin_o) / dist).clamp(-1.0, 1.0);
        let gain_g = 0.5 * (1.0 + sin_rel);
        let gain_d = 0.5 * (1.0 - sin_rel);

        if va > max_a {
            max_a = va;
        }
        if vb > max_b {
            max_b = vb;
        }
        let vag = va * gain_g;
        let vad = va * gain_d;
        let vbg = vb * gain_g;
        let vbd = vb * gain_d;
        if vag > max_a_g {
            max_a_g = vag;
        }
        if vad > max_a_d {
            max_a_d = vad;
        }
        if vbg > max_b_g {
            max_b_g = vbg;
        }
        if vbd > max_b_d {
            max_b_d = vbd;
        }
        let dom = va.max(vb);
        if dom > max_dom {
            max_dom = dom;
            pos_dom = em.position;
        }
    }

    let cap = if max_dom > 1e-4 {
        let dx = pos_dom.x - pos.x;
        let dy = pos_dom.y - pos.y;
        let angle_rel = (dy.atan2(dx) - orientation).sin();
        (angle_rel * max_dom.clamp(0.25, 1.0)).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    (
        max_a.clamp(0.0, 1.0),
        max_b.clamp(0.0, 1.0),
        cap,
        max_a_g.clamp(0.0, 1.0),
        max_a_d.clamp(0.0, 1.0),
        max_b_g.clamp(0.0, 1.0),
        max_b_d.clamp(0.0, 1.0),
    )
}

/// Version accélérée par grille spatiale plate (`O(k)` au lieu de `O(N)`) de
/// [`percevoir_signaux_allies`] (étape 17a). Bris d'égalité déterministe sur
/// `em.id` croissant : résultat strictement identique au parcours linéaire par
/// identifiant croissant.
pub(crate) fn percevoir_signaux_allies_grille(
    grille: &GrillePlate<EmetteurSignal>,
    mon_id: Identifiant,
    pos: Vec2,
    orientation: f32,
    espece_id: u32,
    classe: Classe,
    cfg: &ConfigCulture,
) -> (f32, f32, f32) {
    if !cfg.actif || cfg.portee_signal <= 0.0 || grille.est_vide() {
        return (0.0, 0.0, 0.0);
    }
    let portee = cfg.portee_signal;
    let portee_carre = portee * portee;
    let min = Vec2::new(pos.x - portee, pos.y - portee);
    let max = Vec2::new(pos.x + portee, pos.y + portee);

    let mut max_a = 0.0f32;
    let mut max_b = 0.0f32;
    let mut max_dom = 0.0f32;
    let mut id_dom = u64::MAX;
    let mut pos_dom = Vec2::ZERO;

    grille.parcourir_boite(min, max, |em| {
        if em.id == mon_id {
            return;
        }
        let allie = if espece_id > 0 && em.espece_id > 0 {
            espece_id == em.espece_id
        } else {
            classe == em.classe
        };
        if !allie {
            return;
        }
        let d = em.position - pos;
        let d2 = d.norme_carre();
        if d2 >= portee_carre || d2 < 1e-6 {
            return;
        }
        let atten = 1.0 - d2.sqrt() / portee;
        let va = em.signal_a * atten;
        let vb = em.signal_b * atten;
        if va > max_a {
            max_a = va;
        }
        if vb > max_b {
            max_b = vb;
        }
        let dom = va.max(vb);
        if dom > max_dom || (dom == max_dom && em.id < id_dom) {
            max_dom = dom;
            id_dom = em.id;
            pos_dom = em.position;
        }
    });

    let cap = if max_dom > 1e-4 {
        let dx = pos_dom.x - pos.x;
        let dy = pos_dom.y - pos.y;
        let angle_rel = (dy.atan2(dx) - orientation).sin();
        (angle_rel * max_dom.clamp(0.25, 1.0)).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    (max_a.clamp(0.0, 1.0), max_b.clamp(0.0, 1.0), cap)
}

/// Version accélérée par grille spatiale plate (`O(k)` au lieu de `O(N)`) de
/// [`percevoir_signaux_stereo`] (étape 17a), réutilisant `(sin_o, cos_o)` déjà
/// calculés pour le corps. Résultat strictement identique au bit près au
/// parcours linéaire par identifiant croissant.
#[allow(clippy::too_many_arguments)]
pub(crate) fn percevoir_signaux_stereo_grille(
    grille: &GrillePlate<EmetteurSignal>,
    mon_id: Identifiant,
    pos: Vec2,
    orientation: f32,
    sin_o: f32,
    cos_o: f32,
    espece_id: u32,
    classe: Classe,
    cfg: &ConfigCulture,
) -> (f32, f32, f32, f32, f32, f32, f32) {
    if !cfg.actif || cfg.portee_signal <= 0.0 || grille.est_vide() {
        return (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    }
    let portee = cfg.portee_signal;
    let portee_carre = portee * portee;
    let min = Vec2::new(pos.x - portee, pos.y - portee);
    let max = Vec2::new(pos.x + portee, pos.y + portee);

    let mut max_a = 0.0f32;
    let mut max_b = 0.0f32;
    let mut max_a_g = 0.0f32;
    let mut max_a_d = 0.0f32;
    let mut max_b_g = 0.0f32;
    let mut max_b_d = 0.0f32;
    let mut max_dom = 0.0f32;
    let mut id_dom = u64::MAX;
    let mut pos_dom = Vec2::ZERO;

    grille.parcourir_boite(min, max, |em| {
        if em.id == mon_id {
            return;
        }
        let allie = if espece_id > 0 && em.espece_id > 0 {
            espece_id == em.espece_id
        } else {
            classe == em.classe
        };
        if !allie {
            return;
        }
        let d = em.position - pos;
        let d2 = d.norme_carre();
        if d2 >= portee_carre || d2 < 1e-6 {
            return;
        }
        let dist = d2.sqrt();
        let atten = 1.0 - dist / portee;
        let va = em.signal_a * atten;
        let vb = em.signal_b * atten;
        let sin_rel = ((d.y * cos_o - d.x * sin_o) / dist).clamp(-1.0, 1.0);
        let gain_g = 0.5 * (1.0 + sin_rel);
        let gain_d = 0.5 * (1.0 - sin_rel);

        if va > max_a {
            max_a = va;
        }
        if vb > max_b {
            max_b = vb;
        }
        let vag = va * gain_g;
        let vad = va * gain_d;
        let vbg = vb * gain_g;
        let vbd = vb * gain_d;
        if vag > max_a_g {
            max_a_g = vag;
        }
        if vad > max_a_d {
            max_a_d = vad;
        }
        if vbg > max_b_g {
            max_b_g = vbg;
        }
        if vbd > max_b_d {
            max_b_d = vbd;
        }
        let dom = va.max(vb);
        if dom > max_dom || (dom == max_dom && em.id < id_dom) {
            max_dom = dom;
            id_dom = em.id;
            pos_dom = em.position;
        }
    });

    let cap = if max_dom > 1e-4 {
        let dx = pos_dom.x - pos.x;
        let dy = pos_dom.y - pos.y;
        let angle_rel = (dy.atan2(dx) - orientation).sin();
        (angle_rel * max_dom.clamp(0.25, 1.0)).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    (
        max_a.clamp(0.0, 1.0),
        max_b.clamp(0.0, 1.0),
        cap,
        max_a_g.clamp(0.0, 1.0),
        max_a_d.clamp(0.0, 1.0),
        max_b_g.clamp(0.0, 1.0),
        max_b_d.clamp(0.0, 1.0),
    )
}

/// Code discret d'un couple `(signal_a, signal_b)` dans `0..4` :
/// `0` = silence, `1` = A seul, `2` = B seul, `3` = A+B combinés.
#[inline]
pub fn code_signal(signal_a: f32, signal_b: f32) -> usize {
    let a = usize::from(signal_a >= SEUIL_SIGNAL_VOCAL);
    let b = usize::from(signal_b >= SEUIL_SIGNAL_VOCAL);
    a | (b << 1)
}

/// Télémétrie passive d'information mutuelle du proto-langage (hors empreinte,
/// 100 % lecture seule vis-à-vis des règles du monde).
///
/// - `emission_contexte` (`4 × 5`) : signal émis `{silence, A, B, A+B}` ×
///   contexte écologique `{calme, danger, faim, niche/cache, chasse}` ;
/// - `reception_action` (`4 × 4`) : signal allié reçu `{rien, A, B, A+B}` ×
///   comportement du receveur `{calme, sprint, virage, action_niche}`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatsProtoLangage {
    pub emission_contexte: [[u64; 5]; 4],
    pub reception_action: [[u64; 4]; 4],
    pub imitations_cumulees: u64,
}

impl StatsProtoLangage {
    /// Enregistre une observation d'émission `(code_signal ∈ 0..4, code_contexte ∈ 0..5)`.
    #[inline]
    pub fn noter_emission(&mut self, sig: usize, ctx: usize) {
        if sig < 4 && ctx < 5 {
            self.emission_contexte[sig][ctx] += 1;
        }
    }

    /// Enregistre une observation de réception `(code_ecoute ∈ 0..4, code_action ∈ 0..4)`.
    #[inline]
    pub fn noter_reception(&mut self, recu: usize, action: usize) {
        if recu < 4 && action < 4 {
            self.reception_action[recu][action] += 1;
        }
    }

    /// Information mutuelle de Shannon `I(Signal ; Contexte)` en bits (`≥ 0`).
    pub fn information_mutuelle_emission_bits(&self) -> f32 {
        information_mutuelle_table(&self.emission_contexte)
    }

    /// Information mutuelle de Shannon `I(Écoute ; Action)` en bits (`≥ 0`).
    pub fn information_mutuelle_reception_bits(&self) -> f32 {
        information_mutuelle_table(&self.reception_action)
    }

    /// Calcule l'information mutuelle sur le delta entre `self` et un relevé
    /// précédent `avant` (fenêtre glissante propre sans biais d'accumulation).
    pub fn im_emission_delta_bits(&self, avant: &Self) -> f32 {
        let mut diff = [[0u64; 5]; 4];
        for s in 0..4 {
            for c in 0..5 {
                diff[s][c] =
                    self.emission_contexte[s][c].saturating_sub(avant.emission_contexte[s][c]);
            }
        }
        information_mutuelle_table(&diff)
    }

    /// Calcule l'information mutuelle de réception sur le delta `self - avant`.
    pub fn im_reception_delta_bits(&self, avant: &Self) -> f32 {
        let mut diff = [[0u64; 4]; 4];
        for r in 0..4 {
            for a in 0..4 {
                diff[r][a] =
                    self.reception_action[r][a].saturating_sub(avant.reception_action[r][a]);
            }
        }
        information_mutuelle_table(&diff)
    }
}

fn information_mutuelle_table<const R: usize, const C: usize>(table: &[[u64; C]; R]) -> f32 {
    let mut total = 0u64;
    let mut som_r = [0u64; R];
    let mut som_c = [0u64; C];
    for r in 0..R {
        for c in 0..C {
            let v = table[r][c];
            total += v;
            som_r[r] += v;
            som_c[c] += v;
        }
    }
    if total == 0 {
        return 0.0;
    }
    let inv_tot = 1.0 / total as f64;
    let mut im = 0.0f64;
    for r in 0..R {
        if som_r[r] == 0 {
            continue;
        }
        let pr = som_r[r] as f64 * inv_tot;
        for c in 0..C {
            let v = table[r][c];
            if v == 0 || som_c[c] == 0 {
                continue;
            }
            let prc = v as f64 * inv_tot;
            let pc = som_c[c] as f64 * inv_tot;
            im += prc * (prc / (pr * pc)).log2();
        }
    }
    im.max(0.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let cfg = ConfigCulture::default();
        assert!(!cfg.actif);
        assert_eq!(cfg.entrees_supplementaires(), 0);
        assert_eq!(cfg.sorties_supplementaires(), 0);
        assert!(cfg.valider().is_ok());
    }

    #[test]
    fn information_mutuelle_nulle_sur_bruit_et_elevee_sur_proto_langage() {
        // 1. Signaux indépendants du contexte → I(S; C) = 0 bit.
        let mut bruit = StatsProtoLangage::default();
        for ligne in &mut bruit.emission_contexte {
            ligne.fill(100);
        }
        assert!(
            bruit.information_mutuelle_emission_bits() < 1e-5,
            "un signal aléatoire indépendant doit donner 0 bit"
        );

        // 2. Proto-langage clair : A en danger (ctx=1), B en niche (ctx=3), silence au calme (ctx=0).
        let mut proto = StatsProtoLangage::default();
        proto.emission_contexte[0][0] = 500;
        proto.emission_contexte[1][1] = 500;
        proto.emission_contexte[2][3] = 500;
        let im = proto.information_mutuelle_emission_bits();
        assert!(
            im > 1.5,
            "3 signaux parfaitement corrélés à 3 contextes équiprobables doivent donner log2(3) ≈ 1.585 bits (eu {im})"
        );
    }

    #[test]
    fn perception_signaux_allies_donne_intensite_et_cap() {
        let cfg = ConfigCulture {
            actif: true,
            ..ConfigCulture::default()
        };
        let em = EmetteurSignal {
            id: 2,
            position: Vec2::new(10.0, 20.0),
            signal_a: 0.9,
            signal_b: 0.1,
            bandes_vocales: [0.0; NB_BANDES_VOCALES],
            espece_id: 5,
            classe: Classe::Herbivore,
        };
        // Auditeur au sud (10, 5), orienté est (0 rad) → émetteur au nord = à gauche (cap > 0).
        let (ea, eb, cap) = percevoir_signaux_allies(
            &[em],
            1,
            Vec2::new(10.0, 5.0),
            0.0,
            5,
            Classe::Herbivore,
            &cfg,
        );
        assert!(ea > 0.5 && eb < 0.2);
        assert!(cap > 0.4, "émetteur à gauche doit donner cap > 0, eu {cap}");

        // Autre espèce : signal ignoré.
        let (ea_autre, _, _) = percevoir_signaux_allies(
            &[em],
            1,
            Vec2::new(10.0, 5.0),
            0.0,
            9,
            Classe::Herbivore,
            &cfg,
        );
        assert_eq!(ea_autre, 0.0);
    }

    #[test]
    fn perception_signaux_stereo_differencie_oreille_gauche_et_droite_par_canal() {
        let cfg = ConfigCulture {
            actif: true,
            audition_stereo: true,
            portee_signal: 40.0,
            ..ConfigCulture::default()
        };
        assert_eq!(cfg.entrees_supplementaires(), 7);
        // Émetteur A exactement à gauche (+y) et émetteur B exactement à droite (-y)
        // d'un auditeur en (10, 10) orienté est (0 rad).
        let em_gauche = EmetteurSignal {
            id: 2,
            position: Vec2::new(10.0, 20.0),
            signal_a: 0.8,
            signal_b: 0.0,
            bandes_vocales: [0.0; NB_BANDES_VOCALES],
            espece_id: 5,
            classe: Classe::Herbivore,
        };
        let em_droite = EmetteurSignal {
            id: 3,
            position: Vec2::new(10.0, 0.0),
            signal_a: 0.0,
            signal_b: 0.8,
            bandes_vocales: [0.0; NB_BANDES_VOCALES],
            espece_id: 5,
            classe: Classe::Herbivore,
        };
        let (ea, eb, _, ea_g, ea_d, eb_g, eb_d) = percevoir_signaux_stereo(
            &[em_gauche, em_droite],
            1,
            Vec2::new(10.0, 10.0),
            0.0,
            5,
            Classe::Herbivore,
            &cfg,
        );
        assert!(ea > 0.5 && eb > 0.5);
        assert!(
            ea_g > 0.55 && ea_d < 1e-4,
            "A à gauche → oreille gauche active ({ea_g}), droite quasi nulle ({ea_d})"
        );
        assert!(
            eb_d > 0.55 && eb_g < 1e-4,
            "B à droite → oreille droite active ({eb_d}), gauche quasi nulle ({eb_g})"
        );
    }

    #[test]
    fn perception_signaux_grille_identique_bit_a_bit_au_lineaire() {
        use crate::rng;
        use rand::RngExt;

        let mut generateur = rng::creer(17_002);
        let cfg = ConfigCulture {
            actif: true,
            audition_stereo: true,
            portee_signal: 65.0,
            ..ConfigCulture::default()
        };
        let mut ems = Vec::new();
        for id in 1..=200u64 {
            ems.push(EmetteurSignal {
                id,
                position: Vec2::new(
                    generateur.random_range(0.0..250.0),
                    generateur.random_range(0.0..250.0),
                ),
                signal_a: generateur.random_range(0.0..1.0),
                signal_b: generateur.random_range(0.0..1.0),
                bandes_vocales: [0.0; NB_BANDES_VOCALES],
                espece_id: generateur.random_range(1..=4),
                classe: Classe::Herbivore,
            });
        }
        let mut grille = GrillePlate::new(250.0, 250.0, 32.5);
        grille.reconstruire(0.0, ems.iter().copied().map(|e| (e.position, e)));

        for i in 0..40 {
            let pos = Vec2::new(
                generateur.random_range(0.0..250.0),
                generateur.random_range(0.0..250.0),
            );
            let ori = generateur.random_range(0.0..std::f32::consts::TAU);
            let (sin_o, cos_o) = ori.sin_cos();
            let esp = (i % 4 + 1) as u32;
            let ref_m = percevoir_signaux_allies(&ems, 10, pos, ori, esp, Classe::Herbivore, &cfg);
            let gr_m = percevoir_signaux_allies_grille(
                &grille,
                10,
                pos,
                ori,
                esp,
                Classe::Herbivore,
                &cfg,
            );
            assert_eq!(ref_m.0.to_bits(), gr_m.0.to_bits());
            assert_eq!(ref_m.1.to_bits(), gr_m.1.to_bits());
            assert_eq!(ref_m.2.to_bits(), gr_m.2.to_bits());

            let ref_s = percevoir_signaux_stereo(&ems, 10, pos, ori, esp, Classe::Herbivore, &cfg);
            let gr_s = percevoir_signaux_stereo_grille(
                &grille,
                10,
                pos,
                ori,
                sin_o,
                cos_o,
                esp,
                Classe::Herbivore,
                &cfg,
            );
            assert_eq!(ref_s.0.to_bits(), gr_s.0.to_bits());
            assert_eq!(ref_s.1.to_bits(), gr_s.1.to_bits());
            assert_eq!(ref_s.2.to_bits(), gr_s.2.to_bits());
            assert_eq!(ref_s.3.to_bits(), gr_s.3.to_bits());
            assert_eq!(ref_s.4.to_bits(), gr_s.4.to_bits());
            assert_eq!(ref_s.5.to_bits(), gr_s.5.to_bits());
            assert_eq!(ref_s.6.to_bits(), gr_s.6.to_bits());
        }
    }

    #[test]
    fn spectre_vocal_trois_bandes_stereo_differencie_chaque_bande() {
        let cfg = ConfigCulture {
            actif: true,
            audition_stereo: true,
            spectre_vocal_actif: true,
            observation_comportementale: true,
            portee_signal: 40.0,
            ..ConfigCulture::default()
        };
        assert_eq!(cfg.entrees_supplementaires(), 17);
        assert_eq!(cfg.sorties_supplementaires(), 5);

        let em_g = EmetteurSignal {
            id: 2,
            position: Vec2::new(10.0, 20.0), // gauche (+y)
            signal_a: 0.0,
            signal_b: 0.0,
            bandes_vocales: [0.9, 0.0, 0.4],
            espece_id: 5,
            classe: Classe::Herbivore,
        };
        let em_d = EmetteurSignal {
            id: 3,
            position: Vec2::new(10.0, 0.0), // droite (-y)
            signal_a: 0.0,
            signal_b: 0.0,
            bandes_vocales: [0.0, 0.85, 0.2],
            espece_id: 5,
            classe: Classe::Herbivore,
        };
        let mut grille = GrillePlate::new(50.0, 50.0, 20.0);
        grille.reconstruire(0.0, [em_g, em_d].into_iter().map(|e| (e.position, e)));
        let spec = percevoir_spectre_vocal_stereo_grille(
            &grille,
            1,
            Vec2::new(10.0, 10.0),
            0.0,
            1.0,
            5,
            Classe::Herbivore,
            &cfg,
        );
        assert!(
            spec[0] > 0.6 && spec[1] < 1e-4,
            "bande 0 à gauche : {spec:?}"
        );
        assert!(
            spec[3] > 0.55 && spec[2] < 1e-4,
            "bande 1 à droite : {spec:?}"
        );
        assert!(
            spec[4] > spec[5] && spec[5] > 0.1,
            "bande 2 asymétrique : {spec:?}"
        );
    }
}
