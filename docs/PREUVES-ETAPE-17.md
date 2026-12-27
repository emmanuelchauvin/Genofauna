# Preuves de validation — Étape 17 (Accélération SIMD, Mémoire sociale Palier 2, Outils simples Palier 3 & généralisation OOD)

Date : 26–27 décembre 2026  
Spécification : [`docs/Etape-17.md`](Etape-17.md), [`docs/ROADMAP.md`](ROADMAP.md)  
Code : `crates/genofauna-core/src/{grille.rs,perception.rs,culture.rs,cerveau.rs,memoire_sociale.rs,outils.rs,genome.rs,mutation.rs,creature.rs,reproduction.rs,monde.rs}`, `crates/genofauna-lab/src/{palier2.rs,palier3.rs,score.rs,archipel.rs,main.rs}`, `config/{climat-pression-p23.toml,etape17b-palier2-social.toml,etape17c-paliers23.toml,etape17c-paliers23-pression.toml}`, `genomes/champion-outils-palier3-18ab.json`.

---

## 1. Vérification logicielle et invariants

- `cargo fmt --all` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : **0 avertissement**.
- `cargo test --workspace` : **`408 / 408` tests Rust au vert** à l'issue des correctifs OOD de l'Étape 17 (`313` `genofauna-core` + `9` `genofauna-ffi` + `86` `genofauna-lab`, puis `418 / 418` après l'Étape 18).
- **Empreintes historiques `1–16` strictement intactes** : toutes les briques (`[memoire_sociale]`, `[outils]`, `perception_stereo`) sont 100 % opt-in (`actif = false` par défaut), zéro dépendance externe ajoutée dans `genofauna-core`.
- **Conservation exacte de l'énergie (`Energie(i64)`)** : vérifiée au millième sur **100 %** des tests unitaires et **100 %** des runs locaux et cloud (`2 000 000,0 / 2 000 000,0` exact sur `mega17c`, `17c-stereo 30 h` et `mega18ab`, soit **> 1 768 heures-îlots** cumulées sans aucun écart).

---

## 2. Étape 17a — Accélération SIMD/SoA bit-à-bit exacte

Remplacement du parcours naïf des granules et des signaux vocaux `O(N²)` par :
- `GrilleGranulesSoA` + filtrage vectoriel `AVX2`/`SSE2` à détection dynamique (repli scalaire portable, `r2_lim` dynamique en mode flore) ;
- `GrillePlate<EmetteurSignal>` et `GrillePlate<Crieur>` à bris d'égalité déterministe sur `id` croissant ;
- suppression des réallocations redondantes dans `cerveau.rs`.

**Benchmark reproductible (`--release`, monde dense `923` créatures, `4 167` granules, `2 000` pas mono-cœur)** :

| Version | Temps `2 000` pas | Gain | Identité empreinte |
|---|---:|---:|---|
| Référence Étape 16 | `4 887 ms` | `×1,00` | — |
| **Étape 17a (SoA + AVX2/SSE2 + grilles)** | **`3 318 ms`** | **`−32 %` (`×1,47`)** | **Bit-à-bit identique** |

---

## 3. Étapes 17b & 17c — Mémoire sociale (Palier 2), Outils simples (Palier 3) & Protocole OOD

### 3.1 Architecture physique et neutralité
- **Mémoire sociale individuelle (`memoire_sociale.rs`, `17b` + `17b-bis` + `17b-stereo`)** : table associative fixe sans allocation (`CAPACITE_MEMOIRE_SOCIALE_MAX = 16`), gène évolutif `Genome::memoire_sociale` à coût métabolique exact `Energie(i64)`, dilemme écologique naturel de kleptoparasitisme de poche (transfert exact `Energie(i64)`), témoins, cohésion d'alliés (`reduction_cout_allie_fiable`) / stress face aux tricheurs (`surcout_stress_tricheur`), et perception stéréo bilatérale neutre (`ReputationGauche/Droite`).
- **Objets manipulables & outils simples (`outils.rs`, `17c` + `17c-stereo`)** : pierres inertes (`ObjetOutil`, 0 énergie, coût de portage honnête `cout_port_outil`) et coques dures (`CoqueDure`, énergie exacte prélevée au réservoir et libérée intégralement en 3 granules comestibles uniquement au contact d'une pierre manipulée), perception stéréo bilatérale neutre (`OutilGauche/Droite`, `CoqueGauche/Droite`) et sortie continue `ActionOutil`.
- **Épreuves causales anti-triche & généralisation OOD** :
  - `genofauna-lab palier2` ([palier2.rs](file:///c:/Devs/Genofauna/crates/genofauna-lab/src/palier2.rs)) : partenaire latéralisé à `±0,40 rad` (`±23°`) + contrôle d'ablation causale (`chute ≥ 80 %`) + protocole OOD V2.2 *Fast Weights* (4 paires de signatures permutées inédites sans table `memoire_sociale`) ;
  - `genofauna-lab palier3` ([palier3.rs](file:///c:/Devs/Genofauna/crates/genofauna-lab/src/palier3.rs)) : géométries OOD variées (angles `±0,22`/`±0,36 rad`, distances `5,0`/`6,2 u` pierre et `11,5`/`13,0 u` coque) + contrôle d'ablation sans pierre (`energie_sans ≤ 0,1 u`) ;
  - Verrou cumulatif `IG` dans [score.rs](file:///c:/Devs/Genofauna/crates/genofauna-lab/src/score.rs) : tranches **`2 000–2 999 IG`** (Palier 2) et **`3 000–3 999 IG`** (Palier 3) strictement verrouillées derrière la réussite simultanée des paliers précédents.

---

## 4. Campagnes expérimentales locales et cloud (`> 1 768` heures-îlots)

### 4.1 Synthèse des 3 campagnes principales

| Campagne | Configuration & Durée | Volume simulé | Énergie exacte | Faits marquants |
|---|---|---:|:---:|---|
| **Run nocturne `17b`** *(local)* | `etape17b-palier2-social.toml` (`107 h`) | `428` h-îlots | **OK** | `85–87 %` adoption `memoire_sociale`, différenciation vocale individuelle `L1 = 0,986–1,000` (ablation `100 %`), mais `Δd = 0,00 u` (dilemme social trop doux) |
| **Méga-Run GCP `mega17c-20261226`** *(24 vCPUs Spot)* | `etape17b` + `etape17c` + POET (`60 h` × 4 nœuds + POET) | **`~1 044` h-îlots** | **OK (`5/5`)** | `16/16` îlots en `progression` MODES, record complexité `537,2`, `302 671` innovations Bedau, survie `535,9 s` (`×5,70`, gain plasticité `+17,6 s`), `P2 = 35,0/100` (`L1 = 0,607`, ablation `100 %`). Diagnostic du *bloat* (`208` câbles) → création `climat-pression-p23.toml` + stéréo `17b/17c` |
| **Run local `17c-stereo` 30 h** (`target/run-local-17c-stereo-30h`) | `etape17c-paliers23-pression.toml` (`30 h`, 1 PC) | `120` h-îlots | **OK** | **`1 317 IG` (Palier 1 validé sur 1 seul PC en 30 h !)** : survie `446,7 s` (`×5,39`, `2,0 %` tuées), `CIC = 0,626 b`, `dir B = −0,060`, `4/4` MODES `progression`, câbles maîtrisés (`84–115`), adoption stéréo `82–92 %`, `P2 L1 = 0,189` (ablation `100 %`), `P3` saisie `100 %` (`0 %` cassage) |
| **Méga-Run GCP `mega18ab-20261227`** *(24 vCPUs Spot, 0 préemption, retour `0 USD`)* | `etape18a` (V2.1 + 17b/17c stéréo) + `etape18b` (V2.1 + V2.2 Fast Weights + 17c stéréo) + POET (`40 h` × 4 nœuds + 40 it. POET) | **`~694` h-îlots** | **OK (`5/5`)** | **PREMIÈRE VALIDATION 100 % ÉVOLUTIVE DE L'ÉPREUVE PALIER 3 (OUTILS SIMPLES) EN GÉNÉRALISATION OOD SUR 2 NŒUDS INDÉPENDANTS (`100 / 100` et `70 / 100` sur 10 graines OOD)** ; `116 508` innovations Bedau ; adoption V2.1 `80–95 %` & V2.2 *Fast Weights* `67–92 %` ; POET `max_im_bits = 0,879 b` |

### 4.2 Découverte majeure : émergence 100 % évolutive de l'usage d'outil simple (Palier 3)

Sur le Méga-Run GCP `mega18ab-20261227` (zéro comportement scripté, pression écologique `climat-pression-p23.toml` + perception stéréo `17c-stereo` + cerveau méta-plastique V2.1 à poids bornés `±6`), **deux nœuds indépendants** ont fait émerger des lignées capables de **saisir une pierre, la transporter jusqu'à une coque dure sur des géométries OOD variées, la casser et consommer l'énergie libérée** :

| Champion 100 % évolué | Origine (`mega18ab`) | Saisie pierre *(10 graines OOD)* | Cassage coques *(seuil ≥ 50 %)* | Énergie avec pierre | Énergie sans pierre *(ablation)* | Gain net | Score outil | Verdict `palier3` |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| **[`champion-outils-palier3-18ab.json`](../genomes/champion-outils-palier3-18ab.json)** (`#14118413`, gén. `957`) | `eu4-p23-1 / foret` | **`100,0 %`** | **`100,0 %`** (`10/10`) | **`+34,1 u`** | **`0,0 u`** | **`+34,1 u`** | **`100,0 / 100`** | **VALIDÉ ✓** |
| Candidat `#14340325` *(gén. `1 003`)* | `eu1-p23-2 / foret` | **`100,0 %`** | **`50,0 %`** (`5/10`) | **`+22,5 u`** | **`0,0 u`** | **`+22,5 u`** | **`70,0 / 100`** | **VALIDÉ ✓** |

Analyse du circuit évolué de [`genomes/champion-outils-palier3-18ab.json`](../genomes/champion-outils-palier3-18ab.json) :
- `148` câbles actifs, `40` neurones cachés CTRNN, `173` règles de plasticité locale ABCD (V2.1), `2` neurones neuromodulateurs internes (`#4810`, `#4948`), `capacite_memoire_rapide = 0,35` (V2.2) ;
- survie en `fuite` (`10` graines × `600 s`) : **`539,1 s` (`×3,60` l'étalon, seulement `1,5 %` tuées)** ;
- câblage sensorimoteur spontané sur `CapOutil → H5937 (+0,85)`, `OutilDroite → H6104 (+0,42)`, `CoqueGauche → H4696 (−0,48)`, `CapCoque → H6180 (−1,50)` et `MemoireVal0 → ActionOutil (+3,75)`.

Commande de reproduction exacte (3 secondes sur tout PC) :
```bash
cargo run --release -p genofauna-lab -- palier3 --config config/etape18b-v22-fast-weights.toml --genome genomes/champion-outils-palier3-18ab.json --graines 10
```

---

## 5. Honnêteté scientifique : ce qui est acquis vs ce qui reste à franchir

1. **Acquis vérifiés de l'Étape 17** :
   - **17a SIMD/SoA** : `−32 %` (`×1,47`) bit-à-bit exact (`✅`).
   - **17b & 17c infrastructure + OOD** : physique neutre, perception stéréo bilatérale, épreuves causales OOD `palier2` et `palier3`, tranches `IG 2 000–3 999`, conservation exacte de l'énergie (`✅`).
   - **Épreuve causale `palier3` (usage d'outil simple OOD)** : **validée à `100,0 / 100` sur `10/10` graines OOD** par pure évolution (`genomes/champion-outils-palier3-18ab.json`), avec `0,0 u` sous ablation sans pierre (`✅`).
2. **Limites assumées (expliquant pourquoi le score `IG` global reste à `1 439 IG` — Palier 1)** :
   - **Épreuve `palier2` (reconnaissance individuelle spatiale `Δd ≥ 1,50 u`)** : reste en **pré-émergence** (`L1 = 0,607–1,000` avec chute d'ablation `100 %` sur la réponse vocale, et premiers écarts spatiaux `Δd = +0,64 u` sur `eu4-p23-1`, mais sous le seuil strict `≥ 1,50 u`) ;
   - **Verrou cumulatif `IG`** : aucun génome unique n'a encore combiné *simultanément* Palier 1 (`CIC ≥ 0,30 b` + `dir ≥ 0,03`) + Palier 2 (`Δd ≥ 1,50 u`) + Palier 3 (`≥ 50 %` cassage). Le record officiel `IG` reste donc **`1 439 IG` (Palier 1)** détenu par `genomes/champion-palier1-14e.json`.
   - C'est précisément pour permettre à l'évolution de **cumuler** ces capacités sans détruire les circuits acquis que l'Étape 18 introduit le **Substrat évolutif V2** complet (notamment la **modularité cérébrale protégée anti-bloat `18d`** et le croisement NEAT entre lignées P1 et P3 sur le Méga-Run GCP #2).
