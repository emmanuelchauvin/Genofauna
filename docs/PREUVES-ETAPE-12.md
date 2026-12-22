# Preuves — Étape 12 : Construction de niche physique (stockage, nids, abris & soin juvénile) + Saut qualitatif 3D Unity

Date : 22 décembre 2026  
Statut : **Validée ✅**

---

## 1. Objectif scientifique

Franchir le verrou cognitif identifié sur le SOTA (*JaxLife*) en donnant à la faune la capacité de **modifier physiquement son environnement local** :
- **Transport et stockage de nourriture** (`Creature::energie_transportee`) pour constituer des réserves saisonnières en conservation exacte `Energie(i64)` ;
- **Construction et entretien de nids / abris** (`Nid`, `nid.energie_structure`) offrant protection thermique, camouflage, défense territoriale, protection des caches contre les intrus et **nourrissage parental direct des juvéniles** ;
- **Pression sélective réelle** (passage **12b**) : suppression du GPS longue distance (`portee_repere_nid = 18 u`) et saisons hivernales mordantes (`amplitude_saison_debit = 0,65`, `froid_nuit = 0,42`, `cout_froid_nord = 1,25`) afin de sélectionner une vraie planification et une hausse mesurable de la complexité cérébrale.

---

## 2. Architecture implémentée (100 % opt-in `[niche]`, déterministe, énergie fermée)

- **Module pur** : `crates/genofauna-core/src/niche.rs` (`ConfigNiche`, `Nid`, `percevoir_nids_allies`). Inactif par défaut (`niche.actif = false`), laissant toutes les empreintes historiques des étapes 1 à 11 strictement inchangées.
- **Interface cérébrale évolutive** (`genome.rs`, `mutation.rs`, `reproduction.rs`, `creature.rs`) :
  - **Sortie motrice `RefNeurone::Niche`** (`Genome::biais_niche`) :
    - `< 0,35` : neutre (économie) ;
    - `[0,35 ; 0,72)` : **saisie / dépôt** de nourriture en poche (y compris chez les individus rassasiés afin de stocker les surplus estivaux) ;
    - `≥ 0,72` : **construction / entretien d'un nid** (transfert exact créature → `nid.energie_structure`, érosion lente `0,045/s` retournée exactement au `reservoir` du monde).
  - **3 entrées internes** : `EtatInterne::Transport` (charge portée `[0 ; 1]`), `EtatInterne::AbriNid` (qualité d'abri `[0 ; 1]`) et `EtatInterne::CapNid` (cap local `[−1 ; +1]` limité à `18 u` pour obliger l'usage de la mémoire spatiale CTRNN à longue portée).
- **Effets écologiques & passage 12b** (`monde.rs`) :
  - **Abri thermique** : `−75 %` de coût du froid nord et nocturne dans un nid allié.
  - **Protection & dissimulation** : `−70 %` de dégâts de morsure pour les juvéniles (`−40 %` adultes) et `−55 %` de visibilité.
  - **Défense territoriale** : `+45 %` de dégâts infligés par un propriétaire défendant son nid contre un intrus.
  - **Protection des caches** (`protection_caches_nid = true`) : les granules stockées dans un nid solide (`intégrité ≥ 0,25`) sont protégées contre le pillage par d'autres espèces et leur pourrissement est ralenti `×4`.
  - **Soin parental direct aux juvéniles** (`soin_juveniles_nid = true`) : un dépôt de nourriture dans un nid allié transfère directement l'énergie au juvénile allié le plus affamé du nid (conservation exacte `Energie(i64)` et `BilanEnergie::reserve_attendue()`, avec renforcement hebbien `+0,35` / `+0,30`).
- **Télémétrie & migration** : `CreatureExportee::energie_transportee_milliemes`, `MetriquesModes::pct_porteurs`, comptage de `RefNeurone::Niche` dans la profondeur et les facultés (`/7`), colonnes `nb_nids,energie_nids,depots_caches,pct_porteurs` dans `stats.csv` et `scripts/analyser_run_10.py`.

---

## 3. Validation expérimentale : comparatif 12a vs 12b (24 h simulées)

Deux runs complets de **24 h simulées** (`config/grand-run-nuit-carnivores-10c.toml`, 4 îlots, 4 threads Rayon, checkpoints toutes les 4 h simulées) ont permis de comparer la première mouture (**12a**, hivers doux `0,29` et GPS nid `55 u`) au passage renforcé (**12b**, été ×1,65 / hiver ×0,35, nuits froides `0,42`, portée nid `18 u`, caches protégées + soin juvénile).

| Indicateur (fin de run 24 h) | **12a** (`run-24h-etape12-20261222`) | **12b** (`run-24h-etape12b-20261222`) | Écart / Verrou levé |
|---|---:|---:|---|
| **Dynamique MODES (`progression`)** | `0 / 4` îlots (`équilibre dynamique`) | **`4 / 4` îlots (`progression`)** | **100 % progression** |
| **Neurones cachés actifs (début → fin)** | `10,7–11,7 → 6,6–9,7` (baisse) | **`7,73–7,93 → 10,47–10,68`** | **+33 à +37 % sur 4/4** |
| **Profondeur cérébrale moyenne** | `2,86–3,52` | **`3,96–5,49` (forêt `5,49`, aride `4,88`, savane `4,62`)** | **Record absolu du projet** |
| **Complexité effective MODES** | `41,5–62,9` | **`57,1–62,5`** | Hausse homogène `4/4` |
| **Morphologies distinctes** | `31–45` | **`31–55` (savane `55`, forêt `51`)** | **Record absolu (`55`)** |
| **Discernement `Fruits / (Fruits + Tox.)`** | `16,6–32,5 %` | **`27,9–65,2 %` (polaire `35,7 → 65,2 %`)** | **Record absolu (`65,2 %`)** |
| **Nids actifs en fin de run** | `0–7` (énergie `0–58`) | **`40 / 40` sur `4 / 4` îlots** (`1 366–1 593` u) | **Nids pérennes & entretenus** |
| **Dépôts caches / soins au nid (pic)** | `242–430` | **`3 636` polaire, `2 791` savane, `2 759` forêt, `1 439` aride** | **×6 à ×12** |
| **Porteurs de nourriture (pic)** | `3,7–5,6 %` | **`19,8 %` polaire, `11,2 %` aride, `6,2 %` savane, `5,2 %` forêt** | **1 individu / 5 en polaire** |
| **Chasse embuscade / meute** | `5,9–49,6 %` / `83–88 %` | **`27,2–47,3 %` / `73,7–84,0 %`** | Actif sur `4 / 4` |
| **Énergie globale exacte** | `2 000 000,0 / 2 000 000,0` | **`2 000 000,0 / 2 000 000,0` (OK)** | Conservation au millième |

### Détail par îlot — Run 12b (`target/run-24h-etape12b-20261222`, 1 h 02 réelles)

| Îlot | Pop (H / O / C) | Espèces (Entropie) | Niches | Cachés actifs | Profondeur | Nids fin (`énergie`) | Dépôts max | Porteurs max | MODES |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| **savane** | `643` (`512/109/21`) | `73,5` (`5,25 b`) | `14,1` | `7,81 → 10,68` | `4,05 → 4,62` | `40` (`1 593,1`) | `2 791` | `6,2 %` | **progression** |
| **foret** | `582` (`483/73/27`) | `72,7` (`5,42 b`) | `12,0` | `7,93 → 10,51` | `3,66 → 5,49` | `40` (`1 557,2`) | `2 759` | `5,2 %` | **progression** |
| **polaire** | `297` (`214/76/7`) | `33,8` (`4,18 b`) | `10,6` | `7,73 → 10,47` | `4,14 → 3,96` | `40` (`1 366,5`) | `3 636` | `19,8 %` | **progression** |
| **aride** | `487` (`349/104/33`) | `53,6` (`4,89 b`) | `14,5` | `7,86 → 10,53` | `4,14 → 4,88` | `40` (`1 405,6`) | `1 439` | `11,2 %` | **progression** |

### Champions 12b intégrés dans `genomes/`

| Fichier | Îlot | ID | Descendants | Câbles actifs | Neurones cachés |
|---|---|---:|---:|---:|---:|
| `genomes/herbivore-terrestre-10.json` | aride | `#9090372` | 12 | 29 | 10 |
| `genomes/omnivore-10.json` | aride | `#9070366` | 30 | 37 | 14 |
| `genomes/carnivore-meute-10.json` | savane | `#13352926` | 17 | 37 | 17 |
| `genomes/oiseau-10.json` | aride | `#9090139` | 13 | 34 | 11 |
| `genomes/poisson-10.json` | aride | `#9086304` | 15 | 35 | 15 |
| `genomes/requin-10.json` | savane | `#13364160` | 9 | 37 | 17 |
| `genomes/camoufle-10.json` | savane | `#13352926` | 17 | 37 | 17 |
| `genomes/venimeux-10.json` | savane | `#13358666` | 8 | 38 | 10 |

---

## 4. Pont FFI & Saut qualitatif 3D Unity

- **FFI (`crates/genofauna-ffi/src/archipel_ffi.rs` + `GenofaunaArchipelNative.cs`)** :
  - Support complet de `[niche]`, nouvelle structure `GfNid` + fonction `gf_archipel_nids_ilot`, extension de `GfCreature` (`energie_transportee`, `espece_transportee`, `abri_nid`, `action_niche`, `plasticite_hebb`) et `GfStatIlot::nb_nids`, `genofauna_ffi.dll` recompilée en release.
  - Libellés natifs des nouveaux neurones dans l'inspecteur cerveau Unity (`Transp.`, `Abri`, `CapNid`, `Niche`).
- **Saut qualitatif 3D Unity (`Planete3D`)** :
  - **Textures PBR `1024 × 1024`** (`aniso ×16`, normal maps Sobel) dans `GenerateurTexturesTerrain.cs`.
  - **Shaders `Genofauna3D.shader` & `GenofaunaEau3D.shader`** : vent temps réel dans le vertex shader sur toute la végétation, berges humides brillantes, micro-normales organiques (peau/écailles/feuilles), ombrage ventral, subsurface chlorophylle chaud, écume + caustiques et tone mapping filmique ACES.
  - **Biomes & végétation détaillés** (`RenduTerrain3D.cs`) : forêt dense en massifs (chênes ramifiés à racines-contreforts, sapins étoilés à 7 étages, fougères fines 3 segments, buissons fleuris), polaire enneigé avec **banquise polygonale, icebergs tabulaires et blocs glaciaires fracturés** bleu-cyan, savane avec **champs de hautes herbes dorées ondulant au vent**, grands acacias fourchus, termitières et roseaux de berge.
  - **Animation & rendu faune Étape 12** (`RenduMonde3D.cs`) : corps lisses `10 × 3` en gros plan, flexion vertébrale en virage, respiration thoracique, queue 3 segments, nage ondulante, ailes à battement asymétrique + vol plané + rémiges, pattes articulées avec genoux et pieds/griffes, **nourriture portée visible en gueule**, **nids 3D tressés avec caches empilées**, et priorité stricte de sélection clic sur les créatures.

---

## 5. Tests & vérifications automatisées

- `cargo fmt --all` : **OK**
- `cargo clippy --workspace --all-targets -- -D warnings` : **0 avertissement**
- `cargo test --workspace` : **337 tests passés, 0 échoué** (`271` dans `genofauna-core`, `8` dans `genofauna-ffi`, `58` dans `genofauna-lab`), incluant :
  - `niche::tests::defaut_inactif_et_valide`
  - `niche::tests::nid_integrite_abri_et_cap_directionnel`
  - `monde::tests::niche_construction_erosion_et_conservation_exacte_energie`
  - `monde::tests::niche_transport_saisie_et_depot_conservent_energie`
  - `monde::tests::niche_12b_protection_caches_et_nourrissage_juvenile_conservent_energie`
- **Unity `6000.7.0f1` EditMode** (`TestsContinent.cs` + `TestsRejeu.cs` + `TestsReseau.cs`) : **37/37 passés, 0 échoué**, 0 erreur C# ni shader.
