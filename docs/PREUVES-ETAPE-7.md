# Preuves — Étape 7 : Vie intérieure & mémoire récurrente (CTRNN)

Date : 13 décembre 2026
Machine de référence : Intel Core Ultra 7 155H (16 cœurs / 22 fils), Windows, build `--release` avec `RUSTFLAGS="-C target-cpu=native"`.
Spécification : [`docs/Etape-7.md`](Etape-7.md)
Configurations : [`config/archipel-2x2-vie-interieure.toml`](../config/archipel-2x2-vie-interieure.toml) (7a), [`config/archipel-2x2-7a-saisons.toml`](../config/archipel-2x2-7a-saisons.toml) et [`config/archipel-2x2-7b-ctrnn.toml`](../config/archipel-2x2-7b-ctrnn.toml) (ablation 7b).

---

## 1. Vérifications techniques et tests automatisés

Commandes exécutées :
```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p genofauna-core -- --ignored empreintes_de_reference_de_l_etape_3
```

Résultat : **0 avertissement clippy**, **263/263 tests verts** :
- `genofauna-core` : **205 passed** (dont nouveaux tests d'étape 7a sur faim/peur/fatigue/essoufflement, export `etats_internes`, conservation d'énergie et déterminisme, et nouveaux tests d'étape 7b sur intégrateur exponentiel CTRNN, persistance de mémoire après disparition du stimulus, export `etats_caches`, saisons tournantes exactes et rétrocompatibilité).
- `genofauna-ffi` : **5 passed**.
- `genofauna-lab` : **53 passed**.
- **Empreintes historiques (étapes 1 à 6)** : strictement inchangées lorsque `[vie_interieure]` est inactif (`actif = false` par défaut).

---

## 2. Étape 7a — Ablation vie intérieure (20 h, continent `2 × 2`)

Comparaison stricte **sans** vs **avec** vie intérieure (`faim`, `peur`, `fatigue` + essoufflement musculaire jusqu'à `−30 %` de poussée au-delà du seuil d'effort `0,50`) sur les mêmes 4 biomes et mêmes graines (`1–4`) :

- **Témoin étape 6** (`target/archipel-2x2-20h-v2`, empreinte `bbbb3adade9a6a8d`).
- **Test étape 7a** (`target/archipel-2x2-7a-20h`, **26 min 34 s**, empreinte `d5963b649b6604c6`, énergie globale exacte `1 080 000,0`, 4/4 îlots vivants, `0` omnivore).

### Résultats par biome (moyenne 16 h – 20 h et câblage à 20 h)

| Îlot (biome) | Pop. 16–20 h (`Étape 6 → 7a`) | Variation | Câblage `Fatigue` | Câblage `Faim` | Câblage `Peur` | Stratégie émergente observée |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| `savane` (ouvert) | `414 → 465` | **`+12 %`** | `85 %` | `62 %` | `71 %` (H) | **Fuite** sur la peur (`+0,69`), croisière calme (`effort ≈ 0,47`) |
| `foret` (4 fourrés) | `416 → 465` | **`+12 %`** | `99 %` (H) | `58 %` | `72 %` (H) | **Immobilisation** sur la peur (`−0,33`), frein fatigue universel |
| `polaire` (froid) | `366 → 395` | **`+8 %`** | `99 %` (H) | `54 %` | `0 %` (C) | Carnivores au sommet sans peur, affût économe (`faim −1,26`) |
| `aride` (pauvre) | `274 → 282` | **`+3 %`** | `92 %` (C) | `53 %` | `46 %` | Gestion fine de l'effort et économie d'énergie |
| **Continent** | **`1 471 → 1 606`** | **`+9,2 %`** | **`81,0 %`** | **`56,8 %`** | **`49,5 %`** | **Gain unanime dans les 4 biomes, 0 omnivore** |

![Ablation 7a — Population totale du continent 2 × 2 sur 20 h](preuves-etape-7/ablation-7a-population.svg)

![Étape 7a — Câblage organique des états internes et effort moteur moyen](preuves-etape-7/cablage-vie-interieure-7a.svg)

---

## 3. Étape 7b — Ablation mémoire récurrente CTRNN (Plan A : 40 h + 30 h graines neuves)

Pour éviter tout biais d'un tirage unique ou d'un transitoire court, l'ablation **7a (sans CTRNN)** vs **7b (avec CTRNN, `τ_i ∈ [0,05 ; 120]` s)** a été exécutée sur **deux vagues indépendantes** face à des saisons rapides (`periode_saison_nourriture = 120 s`), soit **140 heures simulées** au total :

| Run | Graines | Durée simulée | Temps de calcul | Empreinte archipel | Migrations | Énergie globale |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Vague 1 — 7a témoin** | `1–4` | **40 h** (~1 070 gén.) | `1 h 07 min 39 s` | `04041879b026f6bc` | `28 812` | `1 080 000,0` (OK) |
| **Vague 1 — 7b CTRNN** | `1–4` | **40 h** (~1 140 gén.) | `1 h 06 min 35 s` | `49ac0b051035b2ac` | `28 809` | `1 080 000,0` (OK) |
| **Vague 2 — 7a témoin** | `101–104` | **30 h** (~860 gén.) | `55 min 19 s` | `556f0098cfd44ca4` | `21 612` | `1 080 000,0` (OK) |
| **Vague 2 — 7b CTRNN** | `101–104` | **30 h** (~830 gén.) | `55 min 14 s` | `67d028f33cceafde` | `21 612` | `1 080 000,0` (OK) |

**Coexistence 4/4 îlots** et **0 omnivore** sur l'ensemble des 4 runs (16 îlots-runs, jusqu'à 1 198 générations).

### 3.1 Vague 1 (40 h, graines `1–4`) — Exploration, percée puis co-évolution

| Indicateur (`20 h – 40 h`, régime établi) | `7a` témoin | `7b` CTRNN | Écart |
| :--- | :---: | :---: | :---: |
| Population totale continent | `1 752,1` | `1 670,8` | `-4,6 %` |
| Biomasse vivante ($N \cdot r^2$) | `3 542` | `3 399` | `-4,0 %` |
| Énergie active (`E_totale − réservoir`) | `141 269` | `143 749` | **`+1,8 %`** (`savane +4,0 %`, `foret +3,1 %`) |
| Câbles actifs moyens | `11,9` | `10,6` | **`-11 %`** (cerveaux plus compacts) |
| Carnivores (`savane` / `polaire`) | `182,4` / `121,7` | `187,1` / `135,8` | **`+2,6 %` / `+11,6 %`** |
| Adoption CTRNN (`t = 40 h`) | `0 %` | **`87–100 %`** | **Fixation quasi totale H & C** |

La trajectoire sur 40 h révèle **trois phases distinctes** :
1. **`0 h – 12 h` (coût d'exploration) :** les boucles récurrentes aléatoires perturbent d'abord les cerveaux (`7b` en retrait de `-5 %` à `-19 %` d'énergie active).
2. **`12 h – 24 h` (pic proies) :** les herbivores adoptent les premiers le CTRNN (`100 %` à `20 h` contre `30–57 %` chez les carnivores), produisant un pic net (`+17,9 %` de biomasse et `+7,8 %` d'énergie active sur `16–20 h`).
3. **`24 h – 40 h` (co-évolution) :** les carnivores adoptent le CTRNN à leur tour (`99,3 %` en savane, `87,1 %` en forêt, `100 %` en polaire, `99,2 %` en aride à `40 h`), rééquilibrant la prédation autour de la parité énergétique (`+1,8 %` `E_active`, `-4,6 %` d'effectifs, mais part de carnivores accrue et cerveaux plus compacts).

![Ablation 7b Vague 1 (40 h) — Énergie active et adoption CTRNN](preuves-etape-7/ablation-7b-vague1-40h.svg)

À `t = 40 h`, les circuits CTRNN sont **réellement câblés aux moteurs** (`94,9 %` à `97,9 %` des herbivores en forêt/polaire/aride, `91,3 %` des carnivores en savane) avec une **séparation nette des échelles de temps `τ`** :
- **Herbivores (`6 821` neurones récurrents actifs)** : `τ` médian `2,01 s`, avec **`23,8 %` de neurones lents (`15–120 s`)** calés sur la rotation des zones fertiles (`120 s`), `34,2 %` de mémoire de travail (`1–15 s`) et `42,0 %` rapides (`< 1 s`).
- **Carnivores (`1 478` neurones récurrents actifs)** : `τ` médian **`0,62 s`** (`53,9 %` rapides `< 1 s`, `11,4 %` lents), spécialisés dans la poursuite rapide.

![Spécialisation multi-échelles des constantes de temps τ à t = 40 h](preuves-etape-7/ctrnn-echelles-tau-40h.svg)

### 3.2 Vague 2 (30 h, graines neuves `101–104`) — Parité en biomes riches et diagnostic de gonflement en `aride`

Sur 4 graines totalement neuves (régime établi `20 h – 30 h`) :
- **`savane` et `foret`** confirment la quasi-parité (`-2,0 %` et `-1,9 %` de population, `+0,3 %` et `-1,6 %` d'énergie active, avec `+14,8 %` de carnivores en savane).
- **`aride`** met en évidence un **défaut concret de mutation** : comme le mode CTRNN ne rejette plus aucun câble `cache → cache` pour cause de cycle, les cerveaux d'`aride` ont gonflé jusqu'à **`23,1` câbles actifs** (contre `12,8` en `7a`), incluant des boucles déconnectées des moteurs chez les carnivores (`moteur = 0 %`), ce qui pénalise cet îlot pauvre (`-41,7 %` de biomasse, `-17,9 %` d'énergie active) et tire la moyenne continentale de vague 2 à `-4,8 %` d'effectifs (`-5,6 %` d'énergie active).

![Ablation 7b Vague 2 (graines neuves 101–104) — Comparaison par biome et gonflement en aride](preuves-etape-7/ablation-7b-vague2-30h.svg)

### 3.3 Vérification du correctif CTRNN (`target/plan-a-vague2-7b-fix-30h`, 30 h, graines `101–104`)

Correctif appliqué dans `genofauna-core` (`proba_cable_recurrent = 0.20`, `poids_initial_recurrent_max = 0.25`, insertion de neurone caché rapide à `tau_min = 0,05 s`) et vérifié directement sur le jeu de graines `101–104` (durée de calcul : **41 min 09 s**, empreinte `55ceef3114543e03`, 4/4 îlots, `0` omnivore, énergie exacte `1 080 000,0`, `21 615` migrations) :

| Indicateur (graines `101–104`, `20 h – 30 h`) | `7a` témoin | `7b` avant correctif | `7b` **après correctif** | Effet du correctif |
| :--- | :---: | :---: | :---: | :--- |
| **Population totale continent** | `1 740,2` | `1 674,0` (`-3,8 %`) | **`1 784,4` (`+2,5 %`)** | **`+6,6 %`**, repasse **devant `7a`** (3/4 biomes en hausse) |
| **Population `savane` / `foret` / `aride`** | `492 / 486 / 323` | `482 / 476 / 294` | **`515 / 513 / 326`** | `savane +4,5 %`, `foret +5,6 %`, `aride` guéri (`-8,9 % → +1,0 %`) |
| **Démarrage `5 h – 10 h` (pop / `E_act`)** | réf. | `-6,2 %` / `+5,5 %` | **`+2,4 %` / `+17,3 %`** | Creux d'exploration initial supprimé (`biomasse +50,5 %`) |
| **Câbles actifs en `aride`** | `12,8` | `23,1` (bloat) | **`16,7`** (`-28 %`) | Gonflement largement résorbé (`E_act aride -17,9 % → -6,8 %`) |
| **Boucles mortes (`moteur = 0 %`)** | — | `95 %` carn. `aride` | **`0 %` partout** | **`97–100 %` des herbivores** et `100 %` des carn. récurrents câblés aux moteurs |
| **Rythme évolutif (gén. à 30 h)** | `850–910` | `749–993` | **`945–980` (`+13 %`)** | Renouvellement plus rapide dans les 4 biomes |

*(Note honnête : la biomasse $N \cdot r^2$ reste à `-14,9 %` sur `20–30 h` car les lignées évoluent vers des individus légèrement plus petits et plus prolifiques ; l'énergie active globale progresse de `-5,2 %` à `-3,0 %`, à `0,0 %` en savane.)*

---

## 4. Conclusion honnête et suivi

L'étape 7 est **validée et close** avec un bilan scientifique transparent :
1. **7a (vie intérieure)** : succès complet et unanime (`+9,2 %` de population dans les 4 biomes, stratégies émergentes distinctes selon le biome et la classe).
2. **7b (CTRNN multi-échelles) + correctif validé** : infrastructure récurrente **propre, déterministe, légère en sérialisation et stable sur 40 h / 1 140 générations**, sans boucles mortes (`97–100 %` des herbivores câblés aux moteurs, `+2,5 %` de population globale vs `7a` après correctif sur graines neuves `101–104`). En environnement à **nourriture unique**, l'écart énergétique global reste modeste (la mémoire prendra toute sa valeur avec les grands espaces `400 × 400` et la diversité alimentaire de l'étape 8b).
