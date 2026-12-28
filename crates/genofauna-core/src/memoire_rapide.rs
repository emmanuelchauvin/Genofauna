//! Mémoire associative interne rapide (*Fast Weights*, étape 18b — Substrat V2.2)
//! et signatures individuelles continues perceptibles.
//!
//! Principes stricts :
//! - **100 % opt-in** (`ConfigMemoireRapide::actif = false` par défaut → toutes
//!   les empreintes historiques des étapes 1 à 18a restent bit à bit intactes
//!   et aucun tirage RNG supplémentaire n'est consommé) ;
//! - **Zéro règle sociale codée en dur** : cette mémoire est un bloc-notes
//!   associatif clé-valeur générique `(clé ∈ [-1 ; 1]^3 → valeur ∈ [-1 ; 1]^2)`
//!   entièrement piloté par le cerveau (`MemoirePorte`, `MemoireValEcrire0/1`) ;
//!   elle ne sait pas ce qu'est un allié, un tricheur ou un objet ;
//! - **Zéro allocation & cache L1** : tableau fixe contigu
//!   (`EMPLACEMENTS_MEMOIRE_MAX = 8`), sans `HashMap`, bris d'égalité strictement
//!   déterministe ;
//! - **Coût métabolique honnête** : proportionnel à `Genome::capacite_memoire_rapide`,
//!   en conservation exacte `Energie(i64)`.

use serde::{Deserialize, Serialize};

use crate::entites::Identifiant;
use crate::geometrie::Vec2;
use crate::grille::{EntreeCorps, GrillePlate};

/// Dimension d'une clé sensorielle continue (signature individuelle / d'objet).
pub const DIM_CLE_MEMOIRE: usize = 3;
/// Dimension d'une valeur associative stockée par emplacement.
pub const DIM_VAL_MEMOIRE: usize = 2;
/// Capacité maximale en dur du carnet associatif (contigu en cache L1).
pub const EMPLACEMENTS_MEMOIRE_MAX: usize = 8;

/// Seuil minimal de la sortie cérébrale `MemoirePorte` pour déclencher une écriture.
pub const SEUIL_PORTE_ECRITURE: f32 = 0.25;
/// Zone morte de saillance `max(|v0|, |v1|)` en mode `ecriture_modulee_par_saillance`
/// (analogue V2.2b de la plasticité à trois facteurs V2.1 : une valeur neutre
/// `[0, 0]` n'efface jamais un souvenir déjà gravé lorsque la porte reste ouverte).
pub const SEUIL_SAILLANCE_ECRITURE: f32 = 0.10;

/// Paramètres de la mémoire rapide (*Fast Weights*) et des signatures
/// individuelles (section `[memoire_rapide]`, inactif par défaut).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigMemoireRapide {
    /// Active la mémoire rapide interne, la perception des signatures
    /// individuelles, les `9` entrées neutres et les `3` sorties d'écriture.
    pub actif: bool,
    /// Nombre maximal d'emplacements simultanément utilisables (`1..=8`).
    pub capacite_max: usize,
    /// Portée de perception de la signature individuelle d'un voisin (u).
    pub portee_signature: f32,
    /// Taux de déclin exponentiel de la force des souvenirs (par seconde).
    pub declin_par_s: f32,
    /// Vitesse de gravure d'une association lorsque `MemoirePorte > seuil` (par s).
    pub vitesse_ecriture: f32,
    /// Coût métabolique continu par seconde à `capacite_memoire_rapide = 1,0`.
    pub cout_memoire_rapide: f32,
    /// Probabilité de muter `Genome::capacite_memoire_rapide` à la naissance.
    pub proba_perturber_capacite: f32,
    /// Écart-type gaussien de mutation de `Genome::capacite_memoire_rapide`.
    pub ecart_type_capacite: f32,
    /// Active l'écriture modulée par la saillance de la valeur (`max(|v0|, |v1|)`,
    /// V2.2b — 100 % opt-in, `false` par défaut pour préserver les empreintes 1–18).
    /// Empêche une porte restée ouverte au repos (`v ≈ [0, 0]`) d'effacer un
    /// souvenir existant, comme la modulation `M(t)` en plasticité V2.1.
    pub ecriture_modulee_par_saillance: bool,
    /// Centre les sorties `MemoireValEcrire0/1` au phénotype (`+0,5` avant bornage
    /// `[0, 1]`, V2.2b — opt-in) afin que `biais = 0,0 ⇒ v = 0,0` (neutre) au lieu
    /// de `−1,0` saturé, et borne les mutations des biais dans `[−0,9 ; +0,9]`.
    pub encodage_valeur_centre: bool,
    /// Active l'écologie sociale répétée (mutualisme vs parasitisme, 100 % opt-in,
    /// V2.2b) : chaque individu possède un tempérament stable statistiquement
    /// indépendant de sa `signature_individuelle` — zéro règle codée dans
    /// `MemoireRapide`.
    pub ecologie_sociale_repetee: bool,
    /// Couple directement le signal biologique `neuromodulateur` (`M(t)`) comme
    /// 3ᵉ facteur d'écriture de `MemoireRapide` (V2.2c — 100 % opt-in, `false`
    /// par défaut pour préserver les empreintes `1–19b`). Exact analogue de la
    /// plasticité V2.1 `Δw ∝ M(t) · e_ij(t)` : zéro règle sociale codée en dur,
    /// mais supprime le goulot de co-découverte `ValenceInterne → MemoireValEcrire0`.
    pub ecriture_par_neuromodulateur: bool,
}

impl Default for ConfigMemoireRapide {
    fn default() -> Self {
        Self {
            actif: false,
            capacite_max: 6,
            portee_signature: 26.0,
            declin_par_s: 0.004,
            vitesse_ecriture: 3.0,
            cout_memoire_rapide: 0.03,
            proba_perturber_capacite: 0.12,
            ecart_type_capacite: 0.10,
            ecriture_modulee_par_saillance: false,
            encodage_valeur_centre: false,
            ecologie_sociale_repetee: false,
            ecriture_par_neuromodulateur: false,
        }
    }
}

impl ConfigMemoireRapide {
    /// Vérifie la cohérence des paramètres de `[memoire_rapide]`.
    pub fn valider(&self) -> Result<(), String> {
        if self.capacite_max == 0 || self.capacite_max > EMPLACEMENTS_MEMOIRE_MAX {
            return Err(format!(
                "memoire_rapide.capacite_max doit être dans 1..={EMPLACEMENTS_MEMOIRE_MAX} ({})",
                self.capacite_max
            ));
        }
        for (nom, val) in [
            ("memoire_rapide.portee_signature", self.portee_signature),
            ("memoire_rapide.vitesse_ecriture", self.vitesse_ecriture),
        ] {
            if !val.is_finite() || val <= 0.0 {
                return Err(format!("{nom} doit être strictement positif ({val})"));
            }
        }
        for (nom, val) in [
            ("memoire_rapide.declin_par_s", self.declin_par_s),
            (
                "memoire_rapide.cout_memoire_rapide",
                self.cout_memoire_rapide,
            ),
            (
                "memoire_rapide.ecart_type_capacite",
                self.ecart_type_capacite,
            ),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 ({val})"));
            }
        }
        if !self.proba_perturber_capacite.is_finite()
            || !(0.0..=1.0).contains(&self.proba_perturber_capacite)
        {
            return Err(
                "memoire_rapide.proba_perturber_capacite doit être dans [0 ; 1]".to_string(),
            );
        }
        Ok(())
    }

    /// Nombre d'emplacements effectivement utilisables pour un gène `cap ∈ [0 ; 1]`.
    #[inline]
    pub fn emplacements_effectifs(&self, capacite_gene: f32) -> usize {
        if !self.actif || capacite_gene <= 0.05 {
            return 0;
        }
        let n = (capacite_gene.clamp(0.0, 1.0) * self.capacite_max as f32).ceil() as usize;
        n.clamp(1, self.capacite_max.min(EMPLACEMENTS_MEMOIRE_MAX))
    }

    /// Entrées neuronales internes ajoutées (`9` si actif : 3 composantes de
    /// signature individuelle, 2 valeurs relues, confiance, 2 projections stéréo
    /// et valence interne ; `0` sinon).
    #[inline]
    pub fn entrees_supplementaires(&self) -> usize {
        if self.actif { 9 } else { 0 }
    }

    /// Sorties neuronales ajoutées (`3` si actif : `MemoirePorte`,
    /// `MemoireValEcrire0`, `MemoireValEcrire1` ; `0` sinon).
    #[inline]
    pub fn sorties_supplementaires(&self) -> usize {
        if self.actif { 3 } else { 0 }
    }
}

/// Calcule une **signature individuelle continue normalisée** dans `[-1 ; 1]^3`
/// (`||s|| = 1`) à partir de l'identifiant unique d'une créature (100 % pur et
/// déterministe, basé sur un mélange *splitmix64*).
#[inline]
pub fn signature_individuelle(id: Identifiant) -> [f32; DIM_CLE_MEMOIRE] {
    let mut x = id.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut next_u = || {
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let z = x ^ (x >> 31);
        // Convertit les 24 bits de poids fort dans [-1 ; +1].
        let u = ((z >> 40) as f32) / ((1u32 << 24) as f32);
        u * 2.0 - 1.0
    };
    let v = [next_u(), next_u(), next_u()];
    normaliser_cle(v)
}

/// Tempérament social binaire stable d'un individu pour le jeu écologique répété
/// (`ecologie_sociale_repetee`, Étape 19b) : `true` = coopérateur/allié fiable,
/// `false` = parasite/tricheur. Dérivé d'un flux *splitmix64* **indépendant** de
/// [`signature_individuelle`] afin qu'aucun réflexe direct sur `SignatureProche0..2`
/// ne puisse prédire le tempérament.
#[inline]
pub fn est_cooperateur_social(id: Identifiant) -> bool {
    let mut x = id
        .wrapping_mul(0xD1B5_4A32_D192_ED03)
        .wrapping_add(0x517C_C1B7_2722_0A95);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) & 1) == 0
}

/// Normalise une clé 3D sur la sphère unité (renvoie `[1, 0, 0]` si quasi nulle).
#[inline]
pub fn normaliser_cle(v: [f32; DIM_CLE_MEMOIRE]) -> [f32; DIM_CLE_MEMOIRE] {
    let n2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if n2 <= 1e-10 {
        [1.0, 0.0, 0.0]
    } else {
        let inv = n2.sqrt().recip();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    }
}

#[inline]
fn produit_scalaire(a: [f32; DIM_CLE_MEMOIRE], b: [f32; DIM_CLE_MEMOIRE]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Un emplacement du carnet associatif rapide (*Fast Weights*).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EmplacementMemoire {
    pub cle: [f32; DIM_CLE_MEMOIRE],
    pub valeur: [f32; DIM_VAL_MEMOIRE],
    /// Force / fraîcheur du souvenir dans `[0 ; 1]` (`0` = libre).
    pub force: f32,
}

/// Carnet associatif différentiable interne d'une créature (V2.2 — zéro allocation).
#[derive(Debug, Clone, PartialEq)]
pub struct MemoireRapide {
    emplacements: [EmplacementMemoire; EMPLACEMENTS_MEMOIRE_MAX],
    nb_actifs: usize,
}

impl Default for MemoireRapide {
    fn default() -> Self {
        Self::vide()
    }
}

impl MemoireRapide {
    /// Crée un carnet associatif vide.
    pub fn vide() -> Self {
        Self {
            emplacements: [EmplacementMemoire::default(); EMPLACEMENTS_MEMOIRE_MAX],
            nb_actifs: 0,
        }
    }

    /// Emplacements (lecture seule, pour empreinte et télémétrie).
    #[inline]
    pub fn emplacements(&self) -> &[EmplacementMemoire; EMPLACEMENTS_MEMOIRE_MAX] {
        &self.emplacements
    }

    /// Nombre d'emplacements actuellement occupés (`force > 0`).
    #[inline]
    pub fn nombre_occupes(&self) -> usize {
        self.nb_actifs
    }

    /// Remet le carnet à zéro (utilisé notamment pour l'ablation causale OOD).
    pub fn effacer(&mut self) {
        self.emplacements = [EmplacementMemoire::default(); EMPLACEMENTS_MEMOIRE_MAX];
        self.nb_actifs = 0;
    }

    /// Lecture différentiable par attention cosinus sur `cle_requete` (supposée
    /// de norme ≈ 1 ; renvoie `([0, 0], 0)` si la requête est nulle ou si aucun
    /// souvenir ne correspond suffisamment).
    pub fn lire(&self, cle_requete: [f32; DIM_CLE_MEMOIRE]) -> ([f32; DIM_VAL_MEMOIRE], f32) {
        const SEUIL_SIM: f32 = 0.25;
        const BETA_ATTENTION: f32 = 5.0;

        if self.nb_actifs == 0 {
            return ([0.0; DIM_VAL_MEMOIRE], 0.0);
        }
        let n2 = cle_requete[0] * cle_requete[0]
            + cle_requete[1] * cle_requete[1]
            + cle_requete[2] * cle_requete[2];
        if n2 <= 1e-8 {
            return ([0.0; DIM_VAL_MEMOIRE], 0.0);
        }
        let q = normaliser_cle(cle_requete);

        let mut poids_bruts = [0.0f32; EMPLACEMENTS_MEMOIRE_MAX];
        let mut max_sim = 0.0f32;
        let mut somme_poids = 0.0f32;
        let mut max_force_sim = 0.0f32;

        for (i, slot) in self.emplacements.iter().enumerate() {
            if slot.force <= 1e-4 {
                continue;
            }
            let sim = produit_scalaire(slot.cle, q);
            if sim > SEUIL_SIM {
                if sim > max_sim {
                    max_sim = sim;
                }
                let fs = slot.force * ((sim - SEUIL_SIM) / (1.0 - SEUIL_SIM));
                if fs > max_force_sim {
                    max_force_sim = fs;
                }
                poids_bruts[i] = sim;
            }
        }
        if max_sim <= SEUIL_SIM {
            return ([0.0; DIM_VAL_MEMOIRE], 0.0);
        }

        let mut val = [0.0f32; DIM_VAL_MEMOIRE];
        for (i, slot) in self.emplacements.iter().enumerate() {
            let sim = poids_bruts[i];
            if sim > SEUIL_SIM {
                let w = slot.force * (BETA_ATTENTION * (sim - max_sim)).exp();
                somme_poids += w;
                val[0] += w * slot.valeur[0];
                val[1] += w * slot.valeur[1];
            }
        }
        if somme_poids <= 1e-8 {
            return ([0.0; DIM_VAL_MEMOIRE], 0.0);
        }
        let inv = 1.0 / somme_poids;
        let confiance = max_force_sim.clamp(0.0, 1.0);
        // Pondérer par `confiance` afin qu'un souvenir quasi effacé tende vers 0.
        (
            [
                (val[0] * inv * confiance).clamp(-1.0, 1.0),
                (val[1] * inv * confiance).clamp(-1.0, 1.0),
            ],
            confiance,
        )
    }

    /// Écriture associative pilotée par le cerveau : grave `(cle, valeur)` dans
    /// l'emplacement correspondant déjà à `cle` (similarité ≥ 0,80), ou sinon
    /// dans l'emplacement libre / le plus faible parmi `0..capacite`.
    pub fn ecrire(
        &mut self,
        cle: [f32; DIM_CLE_MEMOIRE],
        valeur: [f32; DIM_VAL_MEMOIRE],
        porte: f32,
        vitesse_ecriture: f32,
        dt: f32,
        capacite: usize,
    ) -> bool {
        self.ecrire_modulee(cle, valeur, porte, vitesse_ecriture, dt, capacite, false)
    }

    /// Variante opt-in (V2.2b) de [`Self::ecrire`] : si `par_saillance` vaut `true`,
    /// l'intensité d'écriture est multipliée par la saillance normalisée de la
    /// valeur `max(|v0|, |v1|)` hors de la zone morte [`SEUIL_SAILLANCE_ECRITURE`],
    /// empêchant une valeur neutre au repos d'écraser un souvenir existant.
    #[allow(clippy::too_many_arguments)]
    pub fn ecrire_modulee(
        &mut self,
        cle: [f32; DIM_CLE_MEMOIRE],
        valeur: [f32; DIM_VAL_MEMOIRE],
        porte: f32,
        vitesse_ecriture: f32,
        dt: f32,
        capacite: usize,
        par_saillance: bool,
    ) -> bool {
        const SEUIL_MEME_CLE: f32 = 0.80;

        let cap = capacite.min(EMPLACEMENTS_MEMOIRE_MAX);
        if cap == 0 || porte <= SEUIL_PORTE_ECRITURE || dt <= 0.0 {
            return false;
        }
        let n2 = cle[0] * cle[0] + cle[1] * cle[1] + cle[2] * cle[2];
        if n2 <= 1e-8 {
            return false;
        }
        let k_norm = normaliser_cle(cle);
        let v_bornee = [valeur[0].clamp(-1.0, 1.0), valeur[1].clamp(-1.0, 1.0)];
        let intensite_porte =
            ((porte - SEUIL_PORTE_ECRITURE) / (1.0 - SEUIL_PORTE_ECRITURE)).clamp(0.0, 1.0);
        let intensite = if par_saillance {
            let saillance = v_bornee[0].abs().max(v_bornee[1].abs());
            if saillance <= SEUIL_SAILLANCE_ECRITURE {
                return false;
            }
            let saillance_norm = ((saillance - SEUIL_SAILLANCE_ECRITURE)
                / (1.0 - SEUIL_SAILLANCE_ECRITURE))
                .clamp(0.0, 1.0);
            intensite_porte * saillance_norm
        } else {
            intensite_porte
        };
        if intensite <= 1e-4 {
            return false;
        }
        let alpha = (1.0 - (-vitesse_ecriture * intensite * dt).exp()).clamp(0.05, 1.0);

        // 1. Chercher un emplacement existant proche de cette clé.
        let mut idx_match: Option<usize> = None;
        let mut best_sim = SEUIL_MEME_CLE;
        for (i, slot) in self.emplacements.iter().enumerate().take(cap) {
            if slot.force > 1e-4 {
                let sim = produit_scalaire(slot.cle, k_norm);
                if sim >= best_sim {
                    best_sim = sim;
                    idx_match = Some(i);
                }
            }
        }

        let idx = if let Some(i) = idx_match {
            i
        } else {
            // 2. Choisir le premier emplacement libre ou le moins fort (déterministe).
            let mut pire = 0usize;
            let mut force_min = f32::INFINITY;
            for (i, slot) in self.emplacements.iter().enumerate().take(cap) {
                if slot.force <= 1e-4 {
                    pire = i;
                    break;
                }
                if slot.force < force_min {
                    force_min = slot.force;
                    pire = i;
                }
            }
            pire
        };

        let slot = &mut self.emplacements[idx];
        if slot.force <= 1e-4 {
            slot.cle = k_norm;
            slot.valeur = v_bornee;
            slot.force = (0.35 + 0.65 * intensite).clamp(0.0, 1.0);
        } else {
            // Mise à jour douce de l'emplacement existant (ou remplacement si clé différente).
            if idx_match.is_some() {
                slot.cle = normaliser_cle([
                    (1.0 - 0.2 * alpha) * slot.cle[0] + 0.2 * alpha * k_norm[0],
                    (1.0 - 0.2 * alpha) * slot.cle[1] + 0.2 * alpha * k_norm[1],
                    (1.0 - 0.2 * alpha) * slot.cle[2] + 0.2 * alpha * k_norm[2],
                ]);
                slot.valeur[0] =
                    ((1.0 - alpha) * slot.valeur[0] + alpha * v_bornee[0]).clamp(-1.0, 1.0);
                slot.valeur[1] =
                    ((1.0 - alpha) * slot.valeur[1] + alpha * v_bornee[1]).clamp(-1.0, 1.0);
                slot.force = (slot.force + alpha * (1.0 - slot.force)).clamp(0.0, 1.0);
            } else {
                slot.cle = k_norm;
                slot.valeur = v_bornee;
                slot.force = (0.35 + 0.65 * intensite).clamp(0.0, 1.0);
            }
        }
        self.recompter();
        true
    }

    /// Applique le déclin exponentiel lent de la force de tous les souvenirs.
    pub fn decliner(&mut self, dt: f32, declin_par_s: f32) {
        if self.nb_actifs == 0 || declin_par_s <= 0.0 || dt <= 0.0 {
            return;
        }
        let facteur = (-declin_par_s * dt).exp();
        let mut vivants = 0usize;
        for slot in &mut self.emplacements {
            if slot.force > 0.0 {
                slot.force *= facteur;
                if slot.force < 1e-3 {
                    *slot = EmplacementMemoire::default();
                } else {
                    vivants += 1;
                }
            }
        }
        self.nb_actifs = vivants;
    }

    fn recompter(&mut self) {
        self.nb_actifs = self.emplacements.iter().filter(|s| s.force > 1e-4).count();
    }
}

/// Résultat neutre de la perception de la signature individuelle la plus proche
/// et du rappel associé dans `MemoireRapide`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PerceptionMemoireRapide {
    /// Signature 3D continue du voisin le plus proche (`[0, 0, 0]` si aucun).
    pub signature: [f32; DIM_CLE_MEMOIRE],
    /// Valeurs associatives relues dans `MemoireRapide`.
    pub valeur_lue: [f32; DIM_VAL_MEMOIRE],
    /// Confiance/familiarité du rappel dans `[0 ; 1]`.
    pub confiance: f32,
    /// Projection stéréo gauche (`+45°`) de `valeur_lue[0]` dans `[−1 ; +1]`.
    pub memoire_gauche: f32,
    /// Projection stéréo droite (`−45°`) de `valeur_lue[0]` dans `[−1 ; +1]`.
    pub memoire_droite: f32,
}

/// Perçoit la signature individuelle du voisin vivant le plus proche dans
/// `cfg.portee_signature` (hors soi-même, bris d'égalité sur `id` croissant),
/// interroge la `MemoireRapide` de la créature et calcule la projection stéréo
/// purement géométrique de `valeur_lue[0]` selon la direction du voisin.
pub(crate) fn percevoir_memoire_rapide(
    id_soi: Identifiant,
    pos_soi: Vec2,
    orientation_soi: f32,
    memoire: &MemoireRapide,
    grille: &GrillePlate<EntreeCorps>,
    signatures_par_rang: &[[f32; DIM_CLE_MEMOIRE]],
    cfg: &ConfigMemoireRapide,
) -> PerceptionMemoireRapide {
    if !cfg.actif || cfg.portee_signature <= 0.0 || grille.est_vide() {
        return PerceptionMemoireRapide::default();
    }
    let portee = cfg.portee_signature;
    let portee2 = portee * portee;
    let min = Vec2::new(pos_soi.x - portee, pos_soi.y - portee);
    let max = Vec2::new(pos_soi.x + portee, pos_soi.y + portee);

    let mut meilleur: Option<(f32, Identifiant, Vec2, [f32; DIM_CLE_MEMOIRE])> = None;
    grille.parcourir_boite(min, max, |e| {
        if e.rang == u32::MAX || e.id == id_soi {
            return;
        }
        let d2 = (e.position - pos_soi).norme_carre();
        if d2 > portee2 {
            return;
        }
        let remplace = match meilleur {
            None => true,
            Some((d2_m, id_m, _, _)) => {
                d2 < d2_m - 1e-6 || ((d2 - d2_m).abs() <= 1e-6 && e.id < id_m)
            }
        };
        if remplace {
            let sig = signatures_par_rang
                .get(e.rang as usize)
                .copied()
                .unwrap_or_else(|| signature_individuelle(e.id));
            meilleur = Some((d2, e.id, e.position, sig));
        }
    });

    let Some((d2, _, pos_autre, signature)) = meilleur else {
        return PerceptionMemoireRapide::default();
    };

    let (valeur_lue, confiance) = memoire.lire(signature);
    let dist = d2.sqrt();
    let prox = (1.0 - dist / portee).clamp(0.0, 1.0);
    let (sin_o, cos_o) = orientation_soi.sin_cos();
    let dx = pos_autre.x - pos_soi.x;
    let dy = pos_autre.y - pos_soi.y;
    let inv_d = if dist > 1e-6 { 1.0 / dist } else { 0.0 };
    // Coordonnées locales normalisées (avant = +x, gauche = +y).
    let lx = (dx * cos_o + dy * sin_o) * inv_d;
    let ly = (-dx * sin_o + dy * cos_o) * inv_d;
    // Capteurs bilatéraux symétriques à ±45° : (cos 45°, ±sin 45°) = (√2/2, ±√2/2).
    const INV_SQRT2: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let align_g = (lx * INV_SQRT2 + ly * INV_SQRT2).max(0.0);
    let align_d = (lx * INV_SQRT2 - ly * INV_SQRT2).max(0.0);
    let memoire_gauche = (valeur_lue[0] * prox * align_g).clamp(-1.0, 1.0);
    let memoire_droite = (valeur_lue[0] * prox * align_d).clamp(-1.0, 1.0);

    PerceptionMemoireRapide {
        signature,
        valeur_lue,
        confiance,
        memoire_gauche,
        memoire_droite,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let c = ConfigMemoireRapide::default();
        assert!(!c.actif);
        assert_eq!(c.valider(), Ok(()));
        assert_eq!(c.emplacements_effectifs(1.0), 0);
    }

    #[test]
    fn fast_weights_ecrit_et_rappelle_deux_signatures_distinctes_sans_interference() {
        let mut mem = MemoireRapide::vide();
        let cle_allie = normaliser_cle([1.0, 0.0, 0.0]);
        let cle_tricheur = normaliser_cle([0.0, 1.0, 0.0]);
        let cle_inconnu = normaliser_cle([0.0, 0.0, 1.0]);

        // Écriture de deux associations opposées pilotées par la porte.
        assert!(mem.ecrire(cle_allie, [0.9, 0.2], 0.9, 5.0, 0.5, 6));
        assert!(mem.ecrire(cle_tricheur, [-0.9, -0.3], 0.9, 5.0, 0.5, 6));
        assert_eq!(mem.nombre_occupes(), 2);

        let (v_a, c_a) = mem.lire(cle_allie);
        let (v_t, c_t) = mem.lire(cle_tricheur);
        let (v_i, c_i) = mem.lire(cle_inconnu);

        assert!(
            v_a[0] > 0.7 && c_a > 0.7,
            "rappel allié attendu > 0.7, eu {v_a:?} / {c_a}"
        );
        assert!(
            v_t[0] < -0.7 && c_t > 0.7,
            "rappel tricheur attendu < -0.7, eu {v_t:?} / {c_t}"
        );
        assert!(
            v_i[0].abs() < 1e-4 && c_i < 1e-4,
            "inconnu orthogonal doit renvoyer 0"
        );
    }

    #[test]
    fn porte_fermee_ne_modifie_pas_la_memoire_et_declin_efface_lentement() {
        let mut mem = MemoireRapide::vide();
        let cle = signature_individuelle(42);
        assert!(!mem.ecrire(cle, [1.0, 0.0], 0.1, 3.0, 1.0, 4));
        assert_eq!(mem.nombre_occupes(), 0);

        assert!(mem.ecrire(cle, [1.0, 0.0], 0.9, 3.0, 1.0, 4));
        assert_eq!(mem.nombre_occupes(), 1);
        mem.decliner(2000.0, 0.01);
        assert_eq!(
            mem.nombre_occupes(),
            0,
            "le déclin doit finir par libérer le slot"
        );
    }

    #[test]
    fn signatures_individuelles_distinctes_et_normalisees() {
        let s1 = signature_individuelle(101);
        let s2 = signature_individuelle(102);
        let n1 = (s1[0] * s1[0] + s1[1] * s1[1] + s1[2] * s1[2]).sqrt();
        assert!((n1 - 1.0).abs() < 1e-5);
        assert!(produit_scalaire(s1, s2).abs() < 0.99);
    }

    #[test]
    fn ecriture_modulee_par_saillance_preserve_le_souvenir_au_repos() {
        let mut mem_classique = MemoireRapide::vide();
        let mut mem_saillance = MemoireRapide::vide();
        let cle = normaliser_cle([1.0, 0.0, 0.0]);

        assert!(mem_classique.ecrire_modulee(cle, [-0.85, 0.0], 0.9, 5.0, 0.5, 6, false));
        assert!(mem_saillance.ecrire_modulee(cle, [-0.85, 0.0], 0.9, 5.0, 0.5, 6, true));

        // 60 pas au repos avec porte restée ouverte et valeur neutre [0, 0].
        for _ in 0..60 {
            mem_classique.ecrire_modulee(cle, [0.0, 0.0], 0.6, 4.0, 1.0 / 30.0, 6, false);
            assert!(!mem_saillance.ecrire_modulee(cle, [0.0, 0.0], 0.6, 4.0, 1.0 / 30.0, 6, true));
        }

        let (vc, _) = mem_classique.lire(cle);
        let (vs, cs) = mem_saillance.lire(cle);
        assert!(
            vc[0].abs() < 0.05,
            "le mode classique doit effacer vers 0, eu {vc:?}"
        );
        assert!(
            vs[0] < -0.55 && cs > 0.65,
            "le mode saillance doit préserver le souvenir, eu {vs:?} / {cs}"
        );

        // Une nouvelle valeur saillante opposée met bien à jour le souvenir.
        assert!(mem_saillance.ecrire_modulee(cle, [0.9, 0.0], 0.9, 6.0, 1.0, 6, true));
        let (vs2, _) = mem_saillance.lire(cle);
        assert!(
            vs2[0] > 0.6,
            "un événement saillant opposé doit inverser le souvenir, eu {vs2:?}"
        );
    }

    #[test]
    fn temperament_social_equilibre_et_independant_de_la_signature() {
        let mut coop = 0usize;
        let mut sum_coop = [0.0f64; 3];
        let mut sum_par = [0.0f64; 3];
        let mut n_par = 0usize;
        for id in 1..=2000u64 {
            let s = signature_individuelle(id);
            if est_cooperateur_social(id) {
                coop += 1;
                for k in 0..3 {
                    sum_coop[k] += f64::from(s[k]);
                }
            } else {
                n_par += 1;
                for k in 0..3 {
                    sum_par[k] += f64::from(s[k]);
                }
            }
        }
        assert!(
            (880..=1120).contains(&coop),
            "répartition attendue proche de 50/50, eu {coop}/2000"
        );
        for k in 0..3 {
            let diff = (sum_coop[k] / coop as f64 - sum_par[k] / n_par as f64).abs();
            assert!(
                diff < 0.08,
                "corrélation trop forte sur axe {k} entre signature et tempérament : {diff:.3}"
            );
        }
    }

    #[test]
    fn ecriture_par_neuromodulateur_defaut_inactif_et_valide() {
        let c = ConfigMemoireRapide::default();
        assert!(!c.ecriture_par_neuromodulateur);
        assert_eq!(c.valider(), Ok(()));
    }
}
