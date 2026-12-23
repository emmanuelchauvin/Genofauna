# Étape 13 — Communication multi-canaux, proto-langage & culture émergente

**Statut :** ✅ 13a, 13b, grand run continu `100 h`, ablation multi-graines et test causal de *playback* vocal validés (`docs/PREUVES-ETAPE-13.md`).

L'étape 13 ouvre la dimension **collective et culturelle** de l'intelligence dans Genofauna : faire émerger librement des signaux différenciés, des dialectes régionaux et une transmission culturelle intergénérationnelle **sans aucune sémantique codée en dur**.

Comme pour les étapes 10 à 12, tout est **100 % opt-in** (`[culture] actif = false` par défaut → empreintes historiques `1–12` strictement inchangées) et strictement déterministe (`ChaCha8Rng`, `Vec`/`BTreeMap`).

---

## Architecture retenue

### 1. Communication multi-canaux non scriptée (`culture.rs`, `genome.rs`, `mutation.rs`, `monde.rs`)
- **2 sorties vocales continues libres** : `RefNeurone::SignalA` et `RefNeurone::SignalB` (`Creature::signal_a`, `signal_b ∈ [0 ; 1]`, biais `biais_signal_a`, `biais_signal_b`), soumises à un coût métabolique continu (`cout_signal = 0,08 / s` à pleine intensité) pour empêcher le bruit gratuit.
- **3 entrées internes de perception directionnelle** : `EcouteA`, `EcouteB` (intensités atténuées par la distance dans `portee_signal = 45 u` parmi les alliés de la même espèce) et `CapSignal ∈ [−1 ; +1]` (sinus de l'angle relatif vers l'émetteur allié dominant).
- **Aucune règle ne définit le sens de `SignalA` ou `SignalB`** : l'évolution câble librement ce qu'elle veut en amont (peur, faim, nid, proie, neurones cachés CTRNN) et en aval (moteurs, niche, relais vocal).

### 2. Imitation comportementale & transmission culturelle `DeltaNet` (`cerveau.rs`, `flore.rs`, `monde.rs`)
- Cadencée tous les 15 pas (`0,5 s` simulé) pour conjuguer sobriété CPU et apprentissage lisse.
- Chaque apprenant (`en_croissance` avec bonus `×2,0`, ou `plasticite_hebb >= 0,15`) repère le meilleur mentor allié proche (`rayon_imitation = 14 u`, strictement plus âgé et plus riche en énergie, classé par `(descendants, energie)`).
- **Règle d'imitation culturelle locale (`Cerveau::appliquer_imitation_culturelle`)** : rapproche les poids entrants des sorties sociales/vocales/niche (et des sorties motrices uniquement lorsque mentor et apprenant sont alignés `cos(Δθ) > 0,7` — affinage **13b** évitant l'hyper-conformisme moteur), modulée par `0,08 + 0,92 × plasticite_hebb` et `taux_imitation = 0,025`.
- **Transfert culturel gustatif (`MemoireDelta::copier_culturellement`)** : transmet uniquement le **savoir confirmé** du mentor (`saillance_mentor > saillance_moi + 0,05`, affinage **13b** anti-amnésie), permettant aux juvéniles d'apprendre fruits riches et baies toxiques sans avoir à goûter eux-mêmes le poison.

### 3. Preuve mathématique & test causal de *playback* vocal (`culture.rs`, `playback.rs`, `generer_dictionnaire_dialectes.py`)
- **Télémétrie passive (`StatsProtoLangage`, `telemetrie.rs`, `stats.csv`)** : mesure en lecture seule de l'**Information Mutuelle de Shannon** (en bits) `I(Signal ; Contexte)` (`4 × 5`) et `I(Écoute ; Action)` (`4 × 4`), des taux d'émission `% SigA` / `% SigB`, du compteur d'imitations et des facultés combinées `/8`.
- **Test causal de *playback* vocal (`genofauna-lab playback`)** : inspiré de l'éthologie expérimentale (*Cheney & Seyfarth* / *Causal Influence of Communication*, CIC). Sur chaque créature vivante, les entrées sensorielles et états CTRNN sont gelés à l'identique puis soumis à 6 stimuli injectés (`Silence`, `A_gauche`, `A_droite`, `B_gauche`, `B_droite`, `AB_centre`) sur un appel de `0,5 s` (`15` pas). Toute variation de vitesse, d'orientation (attraction vs évitement), d'action niche ou d'écho vocal est **100 % causale** (contrôle négatif garanti à `0,0 %` et `0,000 bit`).
- **Dictionnaire visuel des dialectes (`scripts/generer_dictionnaire_dialectes.py`)** : génère des figures vectorielles SVG comparant `P(Signal | Contexte)` et les effets causaux par biome.

---

## Critères de validation & résultats

- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` : **0 avertissement**.
- `cargo test --workspace` : **100 % au vert** (empreintes historiques `1–12` inchangées, déterminisme strict, conservation exacte `Energie(i64)`).
- Validation expérimentale complète dans [`docs/PREUVES-ETAPE-13.md`](PREUVES-ETAPE-13.md) : **13b 24 h** (`4/4` progression MODES, complexité `91,3`, `I(S;C) = 0,189 b` soutenu / pic `0,724 b`), **grand run continu 100 h** (`8 053` générations, complexité record `94,1`, `τ = 61,9 s`, `96,0 %` dialogue câblé), **ablation A/B multi-graines *from scratch*** (`3 graines × 4 biomes`), et **preuve causale de playback** (`0,0 %` sur contrôle 12b vs jusqu'à **`54,0 %` de répondants** et **`CIC = 0,246 bit`** en 13b).
