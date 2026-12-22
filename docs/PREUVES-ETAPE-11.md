# Preuves — Étape 11 (Plasticité synaptique générale : Hebb neuromodulé sur CTRNN)

**Date :** 2026-12-22  
**Objectif :** doter les cerveaux CTRNN d'une plasticité synaptique générale au cours de la vie (règle d'Oja neuromodulée + rappel homéostatique), validée en conservation exacte d'énergie (`Energie(i64)`), en déterminisme strict et sur runs longs (`2 h`, `24 h` et `48 h` simulées) avec tournoi inter-époques.

---

## 1. Implémentation & vérification technique

- **Opt-in sans régression** : `cognition.plasticite_hebb_active = false` par défaut → toutes les empreintes historiques `1–10c` restent strictement inchangées.
- **Gène & métabolisme** : `Genome::plasticite_hebb ∈ [0 ; 1]` (`genome.rs`, `mutation.rs`, `reproduction.rs`), coût continu `cout_plasticite_hebb` (`cognition.rs`, `monde.rs`).
- **Règle synaptique** (`cerveau.rs`) : `Cerveau::appliquer_hebb_neuromodule` — règle d'Oja bornée à `±4,0` pilotée par `Creature::neuromodulateur ∈ [−1 ; +1]` (récompense repas/chasse `> 0`, douleur morsure/toxine `< 0`, déclin `1,5 s`) et rappel homéostatique lent vers `poids_initiaux`.
- **Télémétrie d'apprentissage en vie** (`telemetrie.rs`, `archipel.rs`, `scripts/analyser_run_10.py`) : `plasticite_hebb_moy` et `derive_synaptique_moy` (`|w(t) − w(0)|` moyen) + checkpoints configurables (`GENOFAUNA_CHECKPOINT_S` avec `flush` CSV immédiat).
- **Tests** : `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` vierge, `cargo test --workspace` : **333/333 verts** (`268` core, `7` ffi, `58` lab), dont :
  - `cerveau::tests::hebb_neuromodule_renforce_sur_recompense_et_affaiblit_sur_punition`
  - `monde::tests::plasticite_hebb_ctrnn_modifie_poids_en_vie_conserve_energie_et_determinisme`

---

## 2. Synthèse des runs de validation (`config/grand-run-nuit-carnivores-10c.toml`)

| Run | Durée sim. (réelle) | Threads | Coexistence H/O/C | MODES `progression` | Espèces / îlot | Profondeur (début → fin) | Embuscade / Meute | Dérive `Δw` |
| --- | --- | ---: | --- | --- | --- | --- | --- | --- |
| **Test court** (`validation-etape11-hebb-2h`) | `2 h` (`5 min`) | `8` | `4/4` îlots | `1/4` (`polaire`) | `42,6 – 77,8` | `3,87–4,46 → 4,18–7,45` | `14,7–18,4 %` / `71–83 %` | `0,033 – 0,037` |
| **Run 24 h** (`run-24h-etape11-20261221`) | `24 h` (`59,6 min`) | `8` | `4/4` îlots | `1/4` (`savane`) | `50,9 – 85,6` | `savane: 3,87 → 5,26` | `13,6–26,5 %` / `79–88 %` | `0,039 – 0,062` |
| **Grand Run 48 h** (`grand-run-48h-etape11-20261221`) | `48 h` (`2 h 37`) | `4` | **`4/4` îlots** | **`3/4` îlots** (`savane`, `aride`, `polaire`) | `48,4 – 80,0` | **4/4 en hausse** (`3,71–4,44 → 4,19–4,56`) | `10,0–21,8 %` / `80–86 %` | **`0,052 – 0,070`** |

- **Conservation exacte de l'énergie** : `2 000 000,0 / 2 000 000,0` sur tous les runs (`32 267` migrations sur le 48 h).
- **Flore vivante N1+N2 + `DeltaNet`** : `DeltaNet` maintenu à `0,49–0,52` sur 48 h avec un ratio `fruits / (fruits + tox.)` de `20–33 %` (`aride : 21,8 % → 30,3 %`).

---

## 3. Tournoi inter-époques `savane` (`6 h → 46 h`, 5 graines, `600 s`)

| Proie | Durée de vie moy. face au prédateur de référence | Gain vs départ | Tuées (tous prédateurs `6–46 h`) |
| --- | ---: | ---: | ---: |
| `proie 5a` (départ `herbivore-terrestre-10.json`) | `187,2 s` | `×1,00` | `0 – 9 %` *(pic `9 %` par `préd. 42 h`)* |
| `proie 6 h` | `548,4 s` | `×2,93` | `0 – 3 %` |
| `proie 18 h` | `598,4 s` | `×3,20` | `0 – 8 %` |
| **`proie 36 h`** | **`597,1 s`** | **`×3,19`** | **`0 %` partout** |
| **`proie 42 h`** | **`598,5 s`** | **`×3,20`** | **`0 %` partout** |
| **`proie 46 h`** | **`585,8 s`** | **`×3,13`** | **`0 %` partout** |

Côté prédateurs, `préd. 42 h` est le plus létal de la matrice (`9 %` sur `proie 5a`, `10 %` sur `proie 12 h`, contre `0 %` pour le prédateur de départ).

---

## 4. Champions 48 h intégrés dans `genomes/`

| Fichier | Îlot source | Câbles actifs | Cachés | `hebb` | `DeltaNet` |
| --- | --- | ---: | ---: | ---: | ---: |
| `genomes/herbivore-terrestre-10.json` | `savane` | `34` | `11` | `0,000` | `0,55` |
| `genomes/omnivore-10.json` | `aride` | `24` | `13` | `0,000` | `0,78` |
| `genomes/carnivore-meute-10.json` | `savane` | `21` | `11` | `0,004` | `0,11` |
| `genomes/oiseau-10.json` | `savane` | `32` | `11` | `0,000` | `0,41` |
| `genomes/poisson-10.json` | `savane` | `52` | `23` | `0,000` | `0,47` |
| `genomes/requin-10.json` | `polaire` | `19` | `10` | `0,031` | `0,06` |
| `genomes/camoufle-10.json` | `savane` | `52` | `23` | `0,000` | `0,54` |
| `genomes/venimeux-10.json` | `aride` | `42` | `15` | `0,000` | `0,48` |
