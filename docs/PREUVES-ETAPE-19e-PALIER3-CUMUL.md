# Preuves de validation — Étape 19e : **Palier 3 cumulatif (`P1 + P2 + P3`) validé à `3 396 IG` par 100 % pure évolution**

Date : 29 décembre 2026  
Champion archivé : [`genomes/champion-palier3-cumul-19e.json`](../genomes/champion-palier3-cumul-19e.json) (`#25740409`, gén. `8 448`)  
Fratrie confirmée : [`genomes/champion-palier3-cumul-19e-b.json`](../genomes/champion-palier3-cumul-19e-b.json) (`#25742281`, gén. `8 449`, **`3 391 IG`**, survie **`×2,03`**)  
Config : [`config/etape19e-unification-niches.toml`](../config/etape19e-unification-niches.toml)  
Campagne cloud : `unif19e-20261229` (`24` vCPUs Spot `c2d-highcpu-8`, **`~1 235` heures-îlots** = `1 200` grille + `~35` POET, `0` préemption, `0` migration refusée, `5/5` énergie exacte `OK`, VMs temporaires supprimées → `0 €` résiduel, relais public `genofauna-relais-public` conservé).

---

## 1. Hypothèse scientifique testée (`19d → 19e`)

Dans `unif19d-20261228` (`450,7` h-îlots), `seuil_speciation = 3,50` avait provoqué une panmixie totale : après `~3 000` générations, la sélection de survie pure (`500,5 s`, `CIC = 0`) avait dilué `P1` et `P2`.

Correctifs appliqués dans [`config/etape19e-unification-niches.toml`](../config/etape19e-unification-niches.toml) :
1. **Spéciation modérée** : `seuil_speciation = 2,0`, `poids_ecologie = 1,2`, `poids_topologie = 0,6`, `seuil_elagage_bloat = 175` (protège les cerveaux fusionnés ~165–205 câbles).
2. **4 niches écologiques spécialisées** (dimensions neuronales strictement identiques pour des migrations 100 % compatibles) :
   - `savane` → **P1** (alarme vocale stéréo, `carnivores_min = 24`, coût vocal réduit) ;
   - `foret` → **P2** (*Fast Weights* V2.2c, arène compacte `175×175`) ;
   - `polaire` → **P3** (outils simples, `90` coques dures à `95 u`, `debit_nourriture = 88,0`) ;
   - `aride` → **P4** (coopération sur objets lourds, `42` lourds à `260 u`, `debit_nourriture = 88,0`).
3. **Flux migratoire tempéré** : `cooldown_migration = 90 s`, `debit_max = 2` sur les liens ouverts.
4. **Amorçage direct `POP_MODE=unif19e`** : les **3 champions cumulatifs `P1+P2`** (`2 348`, `2 231`, `2 187 IG`, archives `champion-social-palier2-19c{,-b,-c}.json`) + `P3` (`100/100`) + `P4` (`82,9/100`) + prédateurs.

---

## 2. Bilan global du run GCP Spot `unif19e-20261229` (`~1 235` h-îlots)

| Nœud | Volume | Temps réel | Migrations locales | Échanges Grille *(refusés)* | Complexité / Bedau | Énergie exacte |
|---|---|---:|---:|---:|---:|:---:|
| `eu1-p23-1` | `75,00 h` × 4 îlots | `6 h 01` | `44 993` | `+1 762 / -1 800` (`0`) | moy `776,0` / `19 610` | **OK** |
| `eu1-p23-2` | `75,00 h` × 4 îlots | `6 h 10` | `44 994` | `+1 714 / -1 800` (`0`) | moy **`904,7`** / `18 604` | **OK** |
| `eu4-p23-1` | `75,00 h` × 4 îlots | `5 h 58` | `44 994` | `+1 760 / -1 800` (`0`) | moy `840,9` / `21 852` | **OK** |
| `eu4-p23-2` | `75,00 h` × 4 îlots | `6 h 02` | `44 992` | `+1 762 / -1 800` (`0`) | moy `775,6` / `24 877` | **OK** |
| `eu1c-poet` | `75 it` × 8 niches | `51 min` | — | — | **pic `1 181,2`** · **`IM 1,323 b`** | **OK** |

*(Total grille : `179 973` migrations locales, `6 998` échanges reçus, `0` refusé, `84 943` innovations Bedau cumulées / `10 641` nouvelles périodes. Panmixie totalement éliminée : **`3,0 à 3,75` espèces en moyenne par îlot à `t = 75 h`**, `[1234]` câblés jusqu'à **`44,3 %`** à `t = 74 h` et `32,2 %` au final. **Nouveaux records absolus POET : `max_complexite_eff = 1 181,2`** *(ancien `992,0`)* **et `max_im_bits = 1,323 bit`** *(ancien `1,019 bit`)*.)*

---

## 3. Percée cumulative : **`7` lignées `P1 + P2 + P3` entre `3 328` et `3 396 IG`**

### Scores officiels `genofauna-lab score --graines-fuite 10` (sur `eu4-p23-1/savane/population-final.json`)

| Génome | **`IG`** | Survie | `P1` (`CIC` / `diff` / `dir B` / `relais`) | `P2` (*score* / `Δd`) | `P3` (*score* / *cass.*) | Empreinte |
|---|---:|---:|---:|---:|---:|---|
| **[`#25740409`](../genomes/champion-palier3-cumul-19e.json)** | **`3 396 IG`** | `162,4 s` (`×1,65`) | `1,030 b` / `100,0` / `−0,722` / `1,000` | `0,39` / `+1,87 u` | `1,00` / `100 %` | `45cff84cc847f7d4` |
| **[`#25742281`](../genomes/champion-palier3-cumul-19e-b.json)** | **`3 391 IG`** | `199,6 s` (`×2,03`) | `1,123 b` / `100,0` / `−0,680` / `1,000` | `0,36` / `+1,88 u` | `0,96` / `100 %` | `28d33c4d68a57347` |
| `#25742284` | **`3 384 IG`** | `144,5 s` (`×1,47`) | `1,134 b` / `100,0` / `−0,737` / `1,000` | `0,51` / `+2,51 u` | `0,93` / `100 %` | `794788ef49b2271c` |
| `#25743195` | **`3 370 IG`** | `183,3 s` (`×1,86`) | `1,124 b` / `100,0` / `−0,701` / `0,986` | **`0,79`** / **`+4,55 u`** | `0,88` / `75 %` | `a3e1d128bde34f87` |
| `#25742821` | **`3 368 IG`** | `118,4 s` (`×1,20`) | `1,064 b` / `100,0` / `−0,750` / `1,000` | `0,46` / `+2,40 u` | `0,89` / `100 %` | `33474a68eb1ac401` |
| `#25745697` | **`3 334 IG`** | `180,2 s` (`×1,83`) | **`1,215 b`** / `100,0` / **`−0,870`** / `1,000` | **`0,79`** / **`+4,92 u`** | `0,74` / `75 %` | `d00f75c1702545bc` |
| `#25744643` | **`3 328 IG`** | **`235,3 s` (`×2,39`)** | `1,123 b` / `100,0` / `−0,715` / `0,983` | `0,46` / `+2,46 u` | `0,77` / `75 %` | `db71159867e1bbea` |

*(Plus `5` autres lignées `P1+P2` validées entre `2 232` et **`2 484 IG`** sur `eu1c-poet/savane_n0`, `eu1-p23-2/polaire`, `eu1-p23-1/polaire` et `eu4-p23-1/savane`, et **`eu4-p23-2`** avec **`+55,5 / +63,0 s`** d'ablation plasticité sur son représentant.)*

### Validation causale anti-triche sur **`10 / 10` graines OOD** (`5 / 5` lignées confirmées)

| Génome | `palier2` (`10` graines OOD) | `palier3` (`10` graines OOD) |
|---|---|---|
| **[`#25740409`](../genomes/champion-palier3-cumul-19e.json)** (`3 396 IG`) | **`53,5 / 100`** (`Δd = +2,68 u`, Allié `4,86` / Tricheur `7,54`, `L1 = 0,171`, **ablation `0,000 u` / `100,0 %`**) | **`97,0 / 100`** (saisie **`100,0 %`**, cassage **`100,0 %`**, `+27,0 u` vs **`0,0 u`**) |
| **[`#25742281`](../genomes/champion-palier3-cumul-19e-b.json)** (`3 391 IG`) | **`52,1 / 100`** (`Δd = +2,75 u`, Allié `4,81` / Tricheur `7,56`, `L1 = 0,129`, **ablation `0,000 u` / `100,0 %`**) | **`98,5 / 100`** (saisie **`100,0 %`**, cassage **`100,0 %`**, `+28,5 u` vs **`0,0 u`**) |
| `#25742284` (`3 384 IG`) | **`53,7 / 100`** (`Δd = +2,66 u`, ablation **`100,0 %`**) | **`92,5 / 100`** (saisie `100,0 %`, cassage `100,0 %`, `+22,5 u` vs `0,0 u`) |
| `#25743195` (`3 370 IG`) | **`56,1 / 100`** (`Δd = +2,76 u`, ablation **`100,0 %`**) | **`68,3 / 100`** (saisie `100,0 %`, cassage `60,0 %`, `+16,3 u` vs `0,0 u`) |
| `#25745697` (`3 334 IG`) | **`55,9 / 100`** (`Δd = +2,87 u`, ablation **`100,0 %`**) | **`80,5 / 100`** (saisie `100,0 %`, cassage `80,0 %`, `+19,5 u` vs `0,0 u`) |

### Circuit émergent 100 % évolué sur [`genomes/champion-palier3-cumul-19e.json`](../genomes/champion-palier3-cumul-19e.json)
- `rayon = 1,045`, `51` neurones cachés CTRNN, `201` câbles actifs (sur `508`), `289` règles méta-plastiques ABCD, `2` modulateurs internes, `fw = 0,106`, `biais_porte = +0,079`, `biais_val0 = −0,178`, `biais_outil = +0,637`.
- **Câblages directs** : `EcouteB → SignalB (+2,964)`, `EcouteBDroite → SignalB (+1,466)`, `EcouteB → Sortie Gauche (−1,211)` (**P1**), `MemoireDroite → Sortie Gauche (+2,236)` & `EcouteADroite → MemoireValEcrire0 (−1,195)` (**P2**), boucle `outil`/`coque` via le CTRNN (**P3**).
- **Radar 6 axes** : **`Éco 70% · Adapt 54% · Comm 96% · Soc 82% · Outil 100% · Cult 100%`**.

### Commandes de reproduction exacte
```bash
cargo run --release -p genofauna-lab -- score --config config/etape19e-unification-niches.toml --genome genomes/champion-palier3-cumul-19e.json --graines-fuite 10
cargo run --release -p genofauna-lab -- palier2 --config config/etape19e-unification-niches.toml --genome genomes/champion-palier3-cumul-19e.json --graines 10
cargo run --release -p genofauna-lab -- palier3 --config config/etape19e-unification-niches.toml --genome genomes/champion-palier3-cumul-19e.json --graines 10
```

---

## 4. Point sur `P4` & prochaine étape (`19f` → **`4 000+ IG`**)

- Sur `500` génomes finaux portant des entrées/sorties `ObjetPhysique` (`427` avec entrées **et** sorties, `870` avec sorties), **seul le fondateur P4 `#121`** (`eu1c-poet/niches/aride_v7/archive-final`, `82,9/100`) valide `palier4` (plus un signal de pré-émergence `4,3/100` sur `eu1-p23-2/aride #16344680`).
- **Cible limpide pour `19f`** : amorcer directement **`champion-palier3-cumul-19e.json` (`3 396 IG`, `P1+P2+P3`)** + **`champion-palier3-cumul-19e-b.json` (`3 391 IG`)** + **`champion-coop-palier4-18v2.json` (`82,9/100`)**, avec une pression écologique P4 renforcée (en particulier sur `aride` et `polaire`) pour franchir le **Palier 4 cumulatif (`≥ 4 000 IG`)**.
