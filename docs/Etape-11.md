# Étape 11 — Plasticité synaptique générale (Hebb neuromodulé sur CTRNN)

**Statut :** ✅ implémentée et validée sur grand run nocturne de **48 h simulées** + tournoi inter-époques (`docs/PREUVES-ETAPE-11.md`).

L'étape 10 a stabilisé la spéciation NEAT, les sens 10b/10c, la méta-évolution PBT et la flore co-évolutive vivante (N1+N2). L'étape 11 franchit un cap cognitif majeur : permettre aux cerveaux CTRNN d'**apprendre de nouveaux comportements moteurs, de chasse, de fuite et sociaux au cours de leur vie**, au-delà de la seule mémoire gustative `DeltaNet` `4 × 4`.

Toutes les règles sont **inactives par défaut** (`cognition.plasticite_hebb_active = false`), afin que toutes les empreintes historiques des étapes 1 à 10c restent strictement bit-à-bit identiques.

---

## Architecture retenue

### 1. Gène de plasticité et signal neuromodulateur (`cognition.rs`, `genome.rs`, `creature.rs`)
- **`Genome::plasticite_hebb ∈ [0 ; 1]`** (`#[serde(default)]`, `0.0` par défaut) : contrôle la vitesse d'adaptation synaptique intra-vie de la créature, soumise à un coût métabolique continu honnête (`cout_plasticite_hebb`, calibré à `0,05 / s` sur les configs `10c`) et mutée/croisée comme un trait continu NEAT.
- **`Creature::neuromodulateur ∈ [−1 ; +1]`** : signal global de récompense/punition qui croît lors d'un repas riche ou d'une morsure réussie (`> 0`), décroît lors d'une morsure subie ou d'une intoxication (`< 0`), et revient exponentiellement vers `0` (`τ = 1,5 s`).

### 2. Règle d'Oja neuromodulée + rappel homéostatique (`cerveau.rs`)
- **`Cerveau::appliquer_hebb_neuromodule`** (O(liens), zéro allocation, poids bornés dans `[−4,0 ; +4,0]`) :
  - `Δw_ij = η · m(t) · y_j · (x_i − y_j · w_ij) − λ_hom · (w_ij − w_ij(0))` ;
  - le terme d'Oja stabilise la norme synaptique sans divergence ;
  - le rappel homéostatique ramène doucement vers les poids génétiques initiaux `poids_initiaux` (prévenant la dérive aveugle tout en gardant un apprentissage mesurable).
- **Télémétrie passive (`telemetrie.rs`, `stats.csv`)** : `plasticite_hebb_moy` et `derive_synaptique_moy` (`|w(t) − w(0)|` moyen sur les cerveaux CTRNN).

### 3. Checkpoints configurables (`genofauna-lab`)
- Support de `GENOFAUNA_CHECKPOINT_S` avec écriture atomique `.tmp → rename` et `flush` CSV immédiat pour sécuriser les runs longs sur portable.

---

## Critères de validation & résultats

- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` : **0 avertissement**.
- `cargo test --workspace` : **333/333** tests au vert (empreintes historiques `1–10c` inchangées, conservation exacte `Energie(i64)`).
- **Grand run nocturne 48 h simulées** (`target/grand-run-48h-etape11-20261221`, voir [`docs/PREUVES-ETAPE-11.md`](PREUVES-ETAPE-11.md)) :
  - **3/4 îlots en `progression` MODES**, coexistence tri-trophique `4/4`, `32 267` migrations, énergie exacte `2 000 000 / 2 000 000` ;
  - dérive synaptique réelle `Δw = 0,052–0,070`, profondeur cérébrale en hausse sur `4/4` îlots (`4,19–4,56`), meutes `80–85,9 %` ;
  - **tournoi inter-époques `savane` (`6 h → 46 h`)** : survie proies face au prédateur de référence **`187,2 s (×1,00) → 598,5 s (×3,20)`**, `0 %` tuées dès `36 h`.
