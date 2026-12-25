//! Cerveau : un réseau de neurones reliés par des câbles pondérés.
//!
//! - des neurones d'**entrée**, un par sortie de capteur (œil × canal) ;
//! - des neurones de **sortie**, un par commande d'organe (déplaceur) ;
//! - des neurones **cachés** (étape 5a), créés par l'évolution ;
//! - des **câbles** `(source, cible, poids, actif)` ; un câble inactif est
//!   gardé (il vient du génome) mais ne compte pas ;
//! - un **biais** par neurone de sortie et par neurone caché.
//!
//! Numérotation des neurones : les entrées d'abord (`0 .. E`), puis les
//! sorties (`E .. E + S`), puis les cachés (`E + S .. E + S + C`).
//!
//! Le réseau est un graphe **sans cycle** : il s'évalue en une passe, dans
//! un **ordre topologique** calculé une fois à la construction. Pour chaque
//! neurone (hors entrées), dans cet ordre :
//! `valeur = biais + Σ poids × valeur de la source`, les câbles entrants
//! étant pris dans l'ordre de la liste ; puis `tanh` pour un caché, et
//! bornage dans `[0, 1]` pour une sortie. Sans neurone caché, c'est
//! exactement le calcul de l'étape 3.

/// Connexion pondérée entre deux neurones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cable {
    /// Neurone de départ (une entrée ou un caché).
    pub source: usize,
    /// Neurone d'arrivée (une sortie ou un caché).
    pub cible: usize,
    pub poids: f32,
    /// Un câble inactif ne compte pas dans l'évaluation.
    pub actif: bool,
}

/// Réseau de neurones d'une créature.
#[derive(Debug, Clone, PartialEq)]
pub struct Cerveau {
    pub nombre_entrees: usize,
    pub nombre_sorties: usize,
    pub nombre_caches: usize,
    pub cables: Vec<Cable>,
    /// Un biais par neurone de sortie, puis par neurone caché.
    pub biais: Vec<f32>,
    /// Plan d'évaluation, calculé à la construction : pour chaque neurone
    /// (hors entrées) dans l'ordre topologique, la tranche de `liens` qui
    /// contient ses câbles entrants actifs.
    etapes: Vec<Etape>,
    /// Câbles entrants actifs `(source, poids)`, rangés par neurone cible.
    liens: Vec<(usize, f32)>,
    /// Poids innés de chaque lien actif à la naissance (parallèle à `liens`,
    /// utilisé par la plasticité hebbienne neuromodulée de l'étape 11 pour le
    /// rappel homéostatique et la mesure de dérive synaptique).
    poids_initiaux: Vec<f32>,
    /// Masque de bits des entrées (0..64) qui atteignent au moins une sortie
    /// via des câbles actifs (permet de sauter les capteurs inutilisés hors
    /// enregistrement de rejeu).
    masque_entrees_lues: u64,
    /// Vrai en mode CTRNN récurrent (étape 7b : cycles autorisés entre
    /// neurones cachés, état continu persistant `h_i(t)`).
    recurrent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Etape {
    neurone: usize,
    debut: usize,
    fin: usize,
}

/// Poids des câbles du cerveau de Braitenberg.
pub const POIDS_BRAITENBERG: f32 = 1.0;
/// Biais des déplaceurs du cerveau de Braitenberg : la créature avance et
/// explore même sans rien voir.
pub const BIAIS_BRAITENBERG: f32 = 0.3;

/// Construction refusée : un câble référence un neurone inexistant, ou le
/// réseau contient un cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErreurCerveau(pub String);

impl Cerveau {
    /// Construit un cerveau et calcule son ordre d'évaluation.
    ///
    /// Refusé si un câble a une source ou une cible inexistante, une source
    /// qui est une sortie, une cible qui est une entrée, ou si le réseau
    /// (câbles actifs **et** inactifs) contient un cycle.
    pub fn nouveau(
        nombre_entrees: usize,
        nombre_sorties: usize,
        nombre_caches: usize,
        cables: Vec<Cable>,
        biais: Vec<f32>,
    ) -> Result<Self, ErreurCerveau> {
        Self::construire(
            nombre_entrees,
            nombre_sorties,
            nombre_caches,
            cables,
            biais,
            false,
        )
    }

    /// Construit un cerveau CTRNN récurrent (étape 7b) : les cycles entre
    /// neurones cachés (y compris auto-boucles) sont autorisés.
    pub fn nouveau_ctrnn(
        nombre_entrees: usize,
        nombre_sorties: usize,
        nombre_caches: usize,
        cables: Vec<Cable>,
        biais: Vec<f32>,
    ) -> Result<Self, ErreurCerveau> {
        Self::construire(
            nombre_entrees,
            nombre_sorties,
            nombre_caches,
            cables,
            biais,
            true,
        )
    }

    fn construire(
        nombre_entrees: usize,
        nombre_sorties: usize,
        nombre_caches: usize,
        cables: Vec<Cable>,
        biais: Vec<f32>,
        recurrent: bool,
    ) -> Result<Self, ErreurCerveau> {
        let total = nombre_entrees + nombre_sorties + nombre_caches;
        if biais.len() != nombre_sorties + nombre_caches {
            return Err(ErreurCerveau(format!(
                "{} biais pour {} sorties et {} neurones cachés",
                biais.len(),
                nombre_sorties,
                nombre_caches
            )));
        }
        let est_sortie = |n: usize| n >= nombre_entrees && n < nombre_entrees + nombre_sorties;
        for c in &cables {
            if c.source >= total || c.cible >= total {
                return Err(ErreurCerveau(format!(
                    "câble {} → {} : neurone inexistant",
                    c.source, c.cible
                )));
            }
            if est_sortie(c.source) || c.cible < nombre_entrees {
                return Err(ErreurCerveau(format!(
                    "câble {} → {} : une sortie ne peut pas émettre, une entrée ne peut pas recevoir",
                    c.source, c.cible
                )));
            }
        }
        let ordre = if recurrent {
            let premier_cache = nombre_entrees + nombre_sorties;
            let mut o = Vec::with_capacity(nombre_caches + nombre_sorties);
            o.extend(premier_cache..total);
            o.extend(nombre_entrees..premier_cache);
            o
        } else {
            ordre_topologique(nombre_entrees, total, &cables)
                .ok_or_else(|| ErreurCerveau("le réseau contient un cycle".to_string()))?
        };

        // Câbles entrants actifs de chaque neurone, dans l'ordre de la liste.
        let mut entrants: Vec<Vec<(usize, f32)>> = vec![Vec::new(); total];
        for c in cables.iter().filter(|c| c.actif) {
            entrants[c.cible].push((c.source, c.poids));
        }
        let mut etapes = Vec::with_capacity(ordre.len());
        let mut liens = Vec::new();
        for &neurone in &ordre {
            let debut = liens.len();
            liens.extend_from_slice(&entrants[neurone]);
            etapes.push(Etape {
                neurone,
                debut,
                fin: liens.len(),
            });
        }
        // Accessibilité inverse depuis les sorties (fonctionne avec ou sans cycles).
        let mut utile = vec![false; total];
        let mut pile: Vec<usize> = (nombre_entrees..nombre_entrees + nombre_sorties).collect();
        for &s in &pile {
            utile[s] = true;
        }
        while let Some(neurone) = pile.pop() {
            for &(source, _) in &entrants[neurone] {
                if !utile[source] {
                    utile[source] = true;
                    pile.push(source);
                }
            }
        }
        let mut masque_entrees_lues = 0u64;
        for (i, &est_utile) in utile.iter().take(nombre_entrees).enumerate() {
            if est_utile {
                if i < 64 {
                    masque_entrees_lues |= 1u64 << i;
                } else {
                    masque_entrees_lues = u64::MAX;
                }
            }
        }

        let poids_initiaux: Vec<f32> = liens.iter().map(|&(_, p)| p).collect();

        Ok(Self {
            nombre_entrees,
            nombre_sorties,
            nombre_caches,
            cables,
            biais,
            etapes,
            liens,
            poids_initiaux,
            masque_entrees_lues,
            recurrent,
        })
    }

    /// Cerveau sans câble ni caché, de biais nuls : toutes les sorties valent 0.
    pub fn vide(nombre_entrees: usize, nombre_sorties: usize) -> Self {
        Self::nouveau(
            nombre_entrees,
            nombre_sorties,
            0,
            Vec::new(),
            vec![0.0; nombre_sorties],
        )
        .expect("un cerveau vide est valide")
    }

    /// Nombre total de neurones.
    pub fn nombre_neurones(&self) -> usize {
        self.nombre_entrees + self.nombre_sorties + self.nombre_caches
    }

    /// Numéro du neurone de la sortie `k`.
    pub fn neurone_sortie(&self, k: usize) -> usize {
        self.nombre_entrees + k
    }

    /// Cerveau de Braitenberg pour le corps fixe (2 yeux, 2 déplaceurs, un
    /// canal) : câblage **croisé excitateur**. L'œil gauche (entrée 0)
    /// commande le déplaceur droit (sortie 1) et l'œil droit (entrée 1) le
    /// déplaceur gauche (sortie 0) ; poids 1, biais 0,3. La créature tourne
    /// vers la nourriture et fonce dessus.
    pub fn braitenberg() -> Self {
        let cable = |source: usize, sortie: usize| Cable {
            source,
            cible: 2 + sortie,
            poids: POIDS_BRAITENBERG,
            actif: true,
        };
        Self::nouveau(
            2,
            2,
            0,
            vec![cable(0, 1), cable(1, 0)],
            vec![BIAIS_BRAITENBERG; 2],
        )
        .expect("le cerveau de Braitenberg est valide")
    }

    /// Calcule les sorties à partir des entrées. `valeurs` est un tampon de
    /// travail (une valeur par neurone), réutilisé d'un appel à l'autre pour
    /// éviter les allocations.
    pub fn evaluer_avec(&self, entrees: &[f32], sorties: &mut [f32], valeurs: &mut Vec<f32>) {
        debug_assert_eq!(entrees.len(), self.nombre_entrees);
        debug_assert_eq!(sorties.len(), self.nombre_sorties);
        let total = self.nombre_neurones();
        if valeurs.len() < total {
            valeurs.resize(total, 0.0);
        }
        let vals = &mut valeurs[..total];
        vals[..self.nombre_entrees].copy_from_slice(entrees);
        let premiere_sortie = self.nombre_entrees;
        let premier_cache = self.nombre_entrees + self.nombre_sorties;
        for etape in &self.etapes {
            let n = etape.neurone;
            let mut somme = self.biais[n - premiere_sortie];
            for &(source, poids) in &self.liens[etape.debut..etape.fin] {
                somme += poids * vals[source];
            }
            vals[n] = if n >= premier_cache {
                somme.tanh()
            } else {
                somme.clamp(0.0, 1.0)
            };
        }
        sorties.copy_from_slice(&vals[premiere_sortie..premier_cache]);
    }

    /// Comme [`Cerveau::evaluer_avec`], avec un tampon temporaire.
    pub fn evaluer(&self, entrees: &[f32], sorties: &mut [f32]) {
        let mut valeurs = Vec::new();
        self.evaluer_avec(entrees, sorties, &mut valeurs);
    }

    /// Valeurs de tous les neurones pour ces entrées (inspection, tests).
    pub fn valeurs(&self, entrees: &[f32]) -> Vec<f32> {
        let mut sorties = vec![0.0; self.nombre_sorties];
        let mut valeurs = Vec::new();
        self.evaluer_avec(entrees, &mut sorties, &mut valeurs);
        valeurs
    }

    /// Nombre de câbles actifs.
    pub fn nombre_cables_actifs(&self) -> usize {
        self.cables.iter().filter(|c| c.actif).count()
    }

    /// Applique un pas de **plasticité hebbienne neuromodulée (règle d'Oja
    /// bornée + rappel homéostatique)** sur les poids actifs du cerveau
    /// (étape 11).
    ///
    /// - `valeurs` : activations courantes de tous les neurones après évaluation ;
    /// - `neuromod` : signal interne dans `[−1 ; +1]` (récompense énergétique > 0,
    ///   douleur / morsure / toxine < 0) ;
    /// - `eta` : pas d'apprentissage effectif (`taux_hebb_max × plasticite_hebb × dt`) ;
    /// - `rappel` : rappel homéostatique lent vers les poids innés (`rappel × dt`).
    pub fn appliquer_hebb_neuromodule(
        &mut self,
        valeurs: &[f32],
        neuromod: f32,
        eta: f32,
        rappel: f32,
    ) {
        const POIDS_HEBB_MAX: f32 = 4.0;
        const FACTEUR_OJA: f32 = 0.15;
        if eta <= 0.0 || self.liens.is_empty() || valeurs.len() < self.nombre_neurones() {
            return;
        }
        let mod_actif = neuromod.abs() > 0.02;
        if !mod_actif && rappel <= 0.0 {
            return;
        }
        for etape in &self.etapes {
            let post = valeurs[etape.neurone];
            let post2 = post * post;
            for k in etape.debut..etape.fin {
                let (source, ref mut poids) = self.liens[k];
                let p_init = self.poids_initiaux[k];
                let mut dw = rappel * (p_init - *poids);
                if mod_actif {
                    let pre = valeurs[source];
                    dw += eta * neuromod * (pre * post - FACTEUR_OJA * post2 * *poids);
                }
                *poids = (*poids + dw).clamp(-POIDS_HEBB_MAX, POIDS_HEBB_MAX);
            }
        }
    }

    /// Applique un pas d'**imitation culturelle** (étape 13b : règle delta
    /// locale sur les liens entrants des neurones de sortie, O(liens), sans
    /// allocation) : rapproche les sorties sociales/vocales (et motrices
    /// uniquement lorsque `inclure_moteurs` est vrai, c.-à-d. mentor et
    /// apprenant alignés) de celles d'un mentor allié performant.
    pub fn appliquer_imitation_culturelle(
        &mut self,
        entrees: &[f32],
        etats_caches: &[f32],
        sorties_apprenant: &[f32],
        sorties_mentor: &[f32],
        taux: f32,
        inclure_moteurs: bool,
    ) -> bool {
        const POIDS_MAX: f32 = 4.0;
        if taux <= 0.0 || self.liens.is_empty() {
            return false;
        }
        let premiere_sortie = self.nombre_entrees;
        let premier_cache = premiere_sortie + self.nombre_sorties;
        let nb_commun = self
            .nombre_sorties
            .min(sorties_apprenant.len())
            .min(sorties_mentor.len());
        let mut modifie = false;

        for etape in &self.etapes {
            let n = etape.neurone;
            if n < premiere_sortie || n >= premier_cache {
                continue;
            }
            let k_sortie = n - premiere_sortie;
            if k_sortie >= nb_commun || (!inclure_moteurs && k_sortie < 2) {
                continue;
            }
            let err = sorties_mentor[k_sortie] - sorties_apprenant[k_sortie];
            if err.abs() < 0.05 {
                continue;
            }
            for &mut (source, ref mut poids) in &mut self.liens[etape.debut..etape.fin] {
                let pre = if source < premiere_sortie {
                    entrees.get(source).copied().unwrap_or(0.0)
                } else if source >= premier_cache {
                    etats_caches
                        .get(source - premier_cache)
                        .copied()
                        .unwrap_or(0.0)
                } else {
                    sorties_apprenant
                        .get(source - premiere_sortie)
                        .copied()
                        .unwrap_or(0.0)
                };
                if pre.abs() > 1e-3 {
                    *poids = (*poids + taux * err * pre).clamp(-POIDS_MAX, POIDS_MAX);
                    modifie = true;
                }
            }
        }
        modifie
    }

    /// Écart moyen `|poids_actuel − poids_initial|` sur les liens actifs :
    /// mesure directe de l'apprentissage synaptique accumulé pendant la vie.
    pub fn derive_synaptique_moyenne(&self) -> f32 {
        if self.liens.is_empty() {
            return 0.0;
        }
        let somme: f32 = self
            .liens
            .iter()
            .zip(self.poids_initiaux.iter())
            .map(|(&(_, p), &p0)| (p - p0).abs())
            .sum();
        somme / self.liens.len() as f32
    }

    /// Évalue un pas d'un cerveau CTRNN récurrent (étape 7b) :
    /// 1. les neurones cachés lisent les entrées courantes et les états cachés
    ///    précédents `h(t)` de façon synchrone, puis se mettent à jour selon
    ///    `h_k(t + dt) = (1 − α_k) · h_k(t) + α_k · tanh(biais_k + Σ w · val)` ;
    /// 2. les sorties lisent les entrées courantes et les nouveaux états
    ///    `h(t + dt)`.
    pub fn evaluer_ctrnn_avec(
        &self,
        entrees: &[f32],
        sorties: &mut [f32],
        etats_caches: &mut [f32],
        alphas_caches: &[f32],
        valeurs: &mut Vec<f32>,
    ) {
        self.evaluer_ctrnn_module_avec(entrees, sorties, etats_caches, alphas_caches, 1.0, valeurs);
    }

    /// Comme [`Cerveau::evaluer_ctrnn_avec`], avec un gain neuromodulateur
    /// émotionnel `gain_cache` appliqué aux neurones cachés (étape 10b ;
    /// `1.0` = comportement strictement identique à 7b).
    pub fn evaluer_ctrnn_module_avec(
        &self,
        entrees: &[f32],
        sorties: &mut [f32],
        etats_caches: &mut [f32],
        alphas_caches: &[f32],
        gain_cache: f32,
        valeurs: &mut Vec<f32>,
    ) {
        debug_assert_eq!(entrees.len(), self.nombre_entrees);
        debug_assert_eq!(sorties.len(), self.nombre_sorties);
        debug_assert_eq!(etats_caches.len(), self.nombre_caches);
        debug_assert_eq!(alphas_caches.len(), self.nombre_caches);
        let premiere_sortie = self.nombre_entrees;
        let premier_cache = self.nombre_entrees + self.nombre_sorties;
        let total = self.nombre_neurones();
        if valeurs.len() < total {
            valeurs.resize(total, 0.0);
        }
        let vals = &mut valeurs[..total];
        vals[..premiere_sortie].copy_from_slice(entrees);
        vals[premier_cache..total].copy_from_slice(etats_caches);

        for etape in &self.etapes[..self.nombre_caches] {
            let n = etape.neurone;
            let k = n - premier_cache;
            let mut somme = self.biais[n - premiere_sortie];
            for &(source, poids) in &self.liens[etape.debut..etape.fin] {
                somme += poids * vals[source];
            }
            let alpha = alphas_caches[k];
            let entree_tanh = if gain_cache == 1.0 {
                somme
            } else {
                somme * gain_cache
            };
            etats_caches[k] = (1.0 - alpha) * etats_caches[k] + alpha * entree_tanh.tanh();
        }

        vals[premier_cache..total].copy_from_slice(etats_caches);
        for etape in &self.etapes[self.nombre_caches..] {
            let n = etape.neurone;
            let mut somme = self.biais[n - premiere_sortie];
            for &(source, poids) in &self.liens[etape.debut..etape.fin] {
                somme += poids * vals[source];
            }
            let s = somme.clamp(0.0, 1.0);
            sorties[n - premiere_sortie] = s;
            vals[n] = s;
        }
    }

    /// Ce cerveau fonctionne-t-il en mode CTRNN récurrent ?
    #[inline]
    pub fn est_recurrent(&self) -> bool {
        self.recurrent
    }

    /// Masque de bits des entrées (0..64) qui peuvent influencer au moins une
    /// sortie via des câbles actifs (`u64::MAX` si une entrée ≥ 64 est lue).
    #[inline]
    pub fn masque_entrees_lues(&self) -> u64 {
        self.masque_entrees_lues
    }
}

/// Ordre topologique des neurones hors entrées (algorithme de Kahn, le plus
/// petit numéro disponible d'abord : ordre déterministe). Tous les câbles,
/// actifs ou non, comptent. `None` s'il y a un cycle.
fn ordre_topologique(nombre_entrees: usize, total: usize, cables: &[Cable]) -> Option<Vec<usize>> {
    // Degré entrant et cibles de chaque neurone.
    let mut degre = vec![0usize; total];
    let mut sortants: Vec<Vec<usize>> = vec![Vec::new(); total];
    for c in cables {
        degre[c.cible] += 1;
        sortants[c.source].push(c.cible);
    }
    let mut pret: std::collections::BTreeSet<usize> =
        (0..total).filter(|&n| degre[n] == 0).collect();
    let mut ordre = Vec::with_capacity(total - nombre_entrees);
    let mut traites = 0;
    while let Some(n) = pret.pop_first() {
        traites += 1;
        if n >= nombre_entrees {
            ordre.push(n);
        }
        for &cible in &sortants[n] {
            degre[cible] -= 1;
            if degre[cible] == 0 {
                pret.insert(cible);
            }
        }
    }
    (traites == total).then_some(ordre)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cable(source: usize, cible: usize, poids: f32) -> Cable {
        Cable {
            source,
            cible,
            poids,
            actif: true,
        }
    }

    #[test]
    fn evaluation_biais_plus_somme_ponderee_bornee() {
        let c = Cerveau::nouveau(
            2,
            2,
            0,
            vec![cable(0, 2, 0.5), cable(1, 2, 0.25), cable(1, 3, -2.0)],
            vec![0.1, 0.5],
        )
        .unwrap();
        let mut sorties = [0.0; 2];
        c.evaluer(&[0.4, 0.8], &mut sorties);
        assert!((sorties[0] - (0.1 + 0.2 + 0.2)).abs() < 1e-6);
        assert_eq!(sorties[1], 0.0, "borné à 0");
        c.evaluer(&[10.0, 0.0], &mut sorties);
        assert_eq!(sorties[0], 1.0, "borné à 1");
    }

    #[test]
    fn braitenberg_croise_les_cables() {
        let c = Cerveau::braitenberg();
        let mut sorties = [0.0; 2];
        c.evaluer(&[0.0, 0.0], &mut sorties);
        assert_eq!(sorties, [0.3, 0.3], "le biais fait avancer");
        // Nourriture vue par l'œil gauche : le déplaceur droit pousse plus.
        c.evaluer(&[0.5, 0.0], &mut sorties);
        assert_eq!(sorties, [0.3, 0.8]);
    }

    #[test]
    fn un_cerveau_vide_ne_commande_rien() {
        let mut sorties = [9.0; 2];
        Cerveau::vide(2, 2).evaluer(&[1.0, 1.0], &mut sorties);
        assert_eq!(sorties, [0.0, 0.0]);
    }

    #[test]
    fn un_neurone_cache_applique_tanh() {
        // Entrée 0 → caché 3 (poids 2, biais 0,1) → sortie 2 (poids 0,5, biais 0,2).
        let c = Cerveau::nouveau(
            1,
            1,
            1,
            vec![cable(2, 1, 0.5), cable(0, 2, 2.0)],
            vec![0.2, 0.1],
        )
        .unwrap();
        let mut sorties = [0.0];
        c.evaluer(&[0.3], &mut sorties);
        let cache = (0.1f32 + 2.0 * 0.3).tanh();
        assert_eq!(sorties[0], 0.2 + 0.5 * cache);
        assert_eq!(c.valeurs(&[0.3])[2], cache);
    }

    #[test]
    fn l_ordre_topologique_evalue_les_caches_avant_leurs_cibles() {
        // Neurones : entrée 0, sortie 1, cachés 2 et 3. Chaîne entrée 0 →
        // caché 3 → caché 2 → sortie 1, câbles donnés dans le désordre :
        // l'ordre d'évaluation doit être 3, 2, puis 1.
        let c = Cerveau::nouveau(
            1,
            1,
            2,
            vec![cable(2, 1, 1.0), cable(3, 2, 1.0), cable(0, 3, 1.0)],
            vec![0.0, 0.0, 0.0],
        )
        .unwrap();
        let ordre: Vec<usize> = c.etapes.iter().map(|e| e.neurone).collect();
        let rang = |n| ordre.iter().position(|&x| x == n).unwrap();
        assert!(rang(3) < rang(2) && rang(2) < rang(1), "ordre {ordre:?}");
        let mut sorties = [0.0];
        c.evaluer(&[0.5], &mut sorties);
        assert_eq!(sorties[0], 0.5f32.tanh().tanh());
    }

    #[test]
    fn un_cable_inactif_ne_compte_pas() {
        let mut inactif = cable(0, 1, 5.0);
        inactif.actif = false;
        let c = Cerveau::nouveau(1, 1, 0, vec![inactif], vec![0.25]).unwrap();
        let mut sorties = [0.0];
        c.evaluer(&[1.0], &mut sorties);
        assert_eq!(sorties[0], 0.25);
        assert_eq!(c.nombre_cables_actifs(), 0);
    }

    #[test]
    fn un_cycle_ou_un_cable_invalide_est_refuse() {
        // Caché 2 ↔ caché 3.
        let cycle = Cerveau::nouveau(
            1,
            1,
            2,
            vec![cable(2, 3, 1.0), cable(3, 2, 1.0)],
            vec![0.0; 3],
        );
        assert!(cycle.unwrap_err().0.contains("cycle"));
        // Une sortie ne peut pas émettre.
        assert!(Cerveau::nouveau(1, 2, 0, vec![cable(1, 2, 1.0)], vec![0.0; 2]).is_err());
        // Neurone inexistant.
        assert!(Cerveau::nouveau(1, 1, 0, vec![cable(0, 7, 1.0)], vec![0.0]).is_err());
    }

    #[test]
    fn hebb_neuromodule_renforce_sur_recompense_et_affaiblit_sur_punition() {
        let mut c = Cerveau::nouveau_ctrnn(1, 1, 0, vec![cable(0, 1, 0.5)], vec![0.0]).unwrap();
        assert_eq!(c.derive_synaptique_moyenne(), 0.0);

        // Co-activation positive avec neuromodulateur positif (récompense) -> poids augmente.
        let valeurs = vec![1.0, 0.8];
        for _ in 0..20 {
            c.appliquer_hebb_neuromodule(&valeurs, 1.0, 0.05, 0.0);
        }
        let apres_rec = c.liens[0].1;
        assert!(apres_rec > 0.5, "récompense doit renforcer : {apres_rec}");
        assert!(c.derive_synaptique_moyenne() > 0.1);

        // Punition (neuromodulateur négatif) -> poids diminue.
        for _ in 0..40 {
            c.appliquer_hebb_neuromodule(&valeurs, -1.0, 0.05, 0.0);
        }
        assert!(
            c.liens[0].1 < apres_rec,
            "punition doit affaiblir : {}",
            c.liens[0].1
        );
    }

    #[test]
    fn imitation_culturelle_rapproche_sorties_du_mentor() {
        let mut c = Cerveau::nouveau(
            2,
            2,
            0,
            vec![
                Cable {
                    source: 0,
                    cible: 2,
                    poids: 0.1,
                    actif: true,
                },
                Cable {
                    source: 1,
                    cible: 3,
                    poids: 0.1,
                    actif: true,
                },
            ],
            vec![0.0, 0.0],
        )
        .unwrap();
        let entrees = [1.0, 1.0];
        let mut sorties = [0.0; 2];
        c.evaluer(&entrees, &mut sorties);
        let mentor = [0.95, 0.05];
        for _ in 0..25 {
            c.evaluer(&entrees, &mut sorties);
            c.appliquer_imitation_culturelle(&entrees, &[], &sorties, &mentor, 0.15, true);
        }
        c.evaluer(&entrees, &mut sorties);
        assert!(
            sorties[0] > 0.8 && sorties[1] < 0.15,
            "l'imitation culturelle doit rapprocher les sorties du mentor (eu {:?})",
            sorties
        );
    }
}
