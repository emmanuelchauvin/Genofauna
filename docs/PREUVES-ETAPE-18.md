# Preuves de validation — Étape 18 (Substrat évolutif V2 : V2.1 Méta-plasticité, V2.2 Fast Weights, V2.3 Physique unifiée & Palier 4, V2.4 Modularité protégée & SIMD/SoA)

Date : 27 décembre 2026  
Spécification : [`docs/SUBSTRAT-V2.md`](SUBSTRAT-V2.md), [`docs/ROADMAP.md`](ROADMAP.md)  
Code : `crates/genofauna-core/src/{cognition.rs,cerveau.rs,memoire_rapide.rs,objets_physiques.rs,culture.rs,genome.rs,mutation.rs,reproduction.rs,creature.rs,monde.rs}`, `crates/genofauna-lab/src/{palier2.rs,palier4.rs,score.rs,main.rs}`, `config/{etape18a-v21-metaplasticite.toml,etape18b-v22-fast-weights.toml,etape18c-v23-physique.toml,etape18d-substrat-v2-complet.toml}`, `genomes/champion-coop-palier4-18v2.json`.

---

## 1. Architecture livrée (4 incréments 100 % opt-in, 0 dépendance externe)

L'Étape 18 implémente l'intégralité du **Substrat évolutif V2** défini dans [`docs/SUBSTRAT-V2.md`](SUBSTRAT-V2.md) sans aucune dépendance externe supplémentaire dans `genofauna-core` et en préservant strictement les empreintes historiques des Étapes `1–17` :

| Incrément | Module(s) cœur | Contenu clé (100 % opt-in, déterministe, énergie exacte `i64`) |
|---|---|---|
| **18a — V2.1 Cerveau méta-plastique** | `cognition.rs`, `cerveau.rs`, `genome.rs`, `mutation.rs` | Règles locales ABCD + trace d'éligibilité `e_ij(t)` (`τ_e ∈ [0,5 ; 15] s`), neurones neuromodulateurs internes évolutifs (`modulateurs_internes`), poids plastiques bornés (`±6`), coût métabolique honnête `cout_synapse_plastique` + `cout_neuromod_interne` |
| **18b — V2.2 Mémoire rapide (*Fast Weights*) & signatures** | `memoire_rapide.rs`, `monde.rs`, `palier2.rs` | Mémoire associative générique clé-valeur (`K_j = 3D → V_j = 2D`, jusqu'à 6 slots) écrite par sorties neuronales (`MemoirePorte`, `MemoireValEcrire0/1`), signatures neutres 3D dérivées de `id`, valence interne continue, épreuve OOD 4 paires de signatures permutées dans `palier2.rs` |
| **18c — V2.3 Physique combinatoire unifiée & Palier 4** | `objets_physiques.rs`, `monde.rs`, `palier4.rs`, `score.rs` | Type unique `ObjetPhysique` (`masse`, `durete`, `integrite`, collision rigide `bloquant`, `energie_interne: Energie`, `ancre`/`lie_a` avec abri thermique et érosion exacte vers le réservoir), 8 entrées stéréo neutres + 3 sorties génériques (`Prehension`, `Impulsion`, `Liaison`), seuil coopératif newtonien continu (un bloc lourd `masse = 8,0`, `durete = 1,85` résiste à 1 créature seule `≤ 1,35` mais cède à `≥ 2` créatures `≥ 2,00`), épreuve causale OOD `genofauna-lab palier4` (double ablation solo + partenaire figé, seuil chute `≥ 80 %`) et tranche `4 000–4 999 IG` |
| **18d — V2.4 Spectre vocal 3 bandes, observation comportementale, modularité protégée & SIMD/SoA** | `culture.rs`, `cognition.rs`, `mutation.rs`, `objets_physiques.rs` | Spectre vocal continu 3 bandes (`VocalBande0..2` + 6 entrées stéréo miroir), 4 entrées neutres d'observation comportementale (`ObsActionPortage/Impulsion/Vocale`, `ObsIssueValence`), modularité cérébrale protégée (`taux_mutation_modules ∈ [0,05 ; 2,0]` + élagage anti-bloat doux des câbles `|w| < 0,025` au-delà de `80` câbles), et `ObjetsPhysiquesSoA` vectorisé **AVX2 8-wide** (prouvé bit-à-bit identique au scalaire par test unitaire) |

---

## 2. Vérification logicielle et tests locaux

- `cargo fmt --all` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : **0 avertissement**.
- `cargo test --workspace` : **`418 / 418` tests Rust au vert** (`321` `genofauna-core` + `9` `genofauna-ffi` + `88` `genofauna-lab`), incluant :
  - `percevoir_objets_soa_simd_identique_bit_a_bit_au_scalaire` (identité bit-à-bit AVX2 vs scalaire) ;
  - `objet_lourd_resiste_en_solo_mais_se_fracture_a_deux` & `energie_strictement_conservee_fracture_et_erosion_liaison` ;
  - `genome_temoin_v22_fast_weights_valide_palier2_ood_sans_memoire_sociale` ;
  - `palier4_valide_duo_et_echoue_sur_solo_et_partenaire_fige`.
- **Tests de fumée `--release` locaux** :
  - `18c` (`config/etape18c-v23-physique.toml`, `600 s`) : `20,04 s` réelles, énergie exacte `2 000 000,0 / 2 000 000,0`.
  - `18d` (`config/etape18d-substrat-v2-complet.toml`, `1 800 s`) : `78,02 s` réelles, énergie exacte `2 000 000,0 / 2 000 000,0`, adoption spontanée immédiate (`V2.1 = 66–87 %`, `V2.2 = 15–37 %`, `V2.3 = 41–69 %`, `V2.4 modP = 66–87 %`).

---

## 3. Méga-Run GCP #2 (`mega18v2-20261227`) — Substrat V2 complet (`624` heures-îlots)

Campagne exécutée sur Google Cloud (`24 vCPUs Spot` répartis en `europe-west1-b`, `europe-west4-a`, `europe-west1-c` + relais VPC `e2-micro`), `0` préemption Spot, arrêt propre et suppression vérifiée des 4 VM temporaires (`0 USD` résiduel, seul `genofauna-relais-public` conservé).

- **Architecture** : `eu1-p23-1` (`config/etape18c-v23-physique.toml`, `36 h` × 4 îlots), `eu1-p23-2`, `eu4-p23-1`, `eu4-p23-2` (`config/etape18d-substrat-v2-complet.toml`, `36 h` × 4 îlots chacun) + `eu1c-poet` (`8` niches POET × `36` itérations × `600 s`).
- **Volume simulé** : **`624` heures-îlots** (`576` h-îlots grille + `48` h-îlots POET), **`92 439` nouvelles innovations Bedau** sur la grille (`22,8–24,5` espèces/îlot), **`2 851` migrations inter-nœuds reçues**, **conservation exacte de l'énergie `5 / 5` nœuds**.

### 3.1 Adoption spontanée des 4 piliers V2 et victoire contre le *bloat* cérébral

| Nœud (36 h simulées) | Config | Câbles moyens *(vs `208` en `17c`)* | V2.1 Méta-plast. | V2.1 Neuromod. | V2.2 Fast Weights | V2.3 Physique | V2.4 Mod. protégée | V2.4 Voc/Obs | Énergie exacte |
|---|---|---:|---:|---:|---:|---:|---:|---:|:---:|
| `eu1-p23-1` | `18c` | `67,9–82,6` | `85–93 %` | `79–90 %` | `79–90 %` | `79–89 %` | `0–62 %` *(migrants)* | `0 %` | **OK** |
| `eu1-p23-2` | `18d` complet | `77,1–79,8` | `79–93 %` | `75–90 %` | `76–91 %` | `75–90 %` | `79–93 %` | `75–90 %` | **OK** |
| `eu4-p23-1` | `18d` complet | `73,4–116,2` | `87–95 %` | `82–93 %` | `82–88 %` | `82–93 %` | `87–95 %` | `82–93 %` | **OK** |
| `eu4-p23-2` | `18d` complet | `85,6–93,7` | `83–94 %` | `77–92 %` | `78–92 %` | `75–92 %` | `83–94 %` | `75–92 %` | **OK** |
| `eu1c-poet` *(8 niches)* | `18d` complet | `62,6–111,5` | `79–95 %` | `67–92 %` | `44–92 %` | `62–92 %` | `79–95 %` | `63–92 %` | **OK** |

L'élagage doux et la modularité protégée (`18d`) divisent par plus de `2` le *bloat* cérébral observé en `mega17c` (`73–93` câbles vs `208`) tout en maintenant une adoption massive (`75–95 %`) des 4 piliers du Substrat V2.

### 3.2 Scores `IG` et record d'apprentissage intra-vie par méta-plasticité V2.1

| Nœud | Score `IG` | Survie `fuite` *(tuées)* | Ablation méta-plast. V2.1 | `CIC` *(bits)* | `P2` Fast Weights | `P3` Outils |
|---|---:|---:|---:|---:|---:|---:|
| `eu1-p23-1` (`18c`) | `671 IG` | `380,2 s` (`×2,72`, `0 %`) | `+0,0 s` | `0,256 b` (`diff 40,7`, `relais 0,292`) | `0,00` | **`0,90` (`cass. 100 %`)** |
| `eu1-p23-2` (`18d`) | `629 IG` | **`534,3 s` (`×4,22`, `0 %`)** | `+11,4 s` | `0,030 b` | `0,00` | `0,25` |
| `eu4-p23-1` (`18d`) | `471 IG` | `333,7 s` (`×2,63`, `1 %`) | `+0,0 s` | `0,017 b` | `0,00` | `0,06` |
| `eu4-p23-2` (`18d`) | `828 IG` | `496,1 s` (`×3,91`, `0 %`) | **`+67,1 s` *(record)*** | `0,265 b` (`dir −0,104`) | `0,07` (`Δd +0,06 u`, pic `+0,82 u`) | `0,12` |

- **Record de gain causal d'apprentissage intra-vie (`+67,1 s`)** : sur `eu4-p23-2`, la suppression des règles locales de méta-plasticité V2.1 fait chuter la survie moyenne de `496,1 s` à `429,0 s` (presque `×4` le gain mesuré en Étape 16/17).
- **Seconde validation indépendante Palier 3 OOD sous physique V2.3** : `eu1-p23-1 / polaire #9069506` (gén. `185`, `109` câbles) obtient **`100,0 %` saisie, `100,0 %` cassage (`10/10` graines OOD), `+20,8 u` vs `0,0 u` ablation → `90,8 / 100 VALIDÉ ✓`**.

### 3.3 Percée majeure : première validation 100 % évolutive de l'épreuve Palier 4 (coopération sur objet lourd OOD)

Sur les `288` candidats extraits des `24` populations finales (grille + POET) et vérifiés sur **`10` graines OOD complètes** (`--graines 10`) face à 3 témoins négatifs :

| Génome (`--graines 10`) | Origine | Fracture Duo *(seuil ≥ 50 %)* | Fracture Solo *(ablation)* | Partenaire figé *(ablation)* | Chute ablation *(seuil ≥ 80 %)* | Énergie mangée *(duo vs ablation)* | Score `palier4` | Verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| `herbivore-terrestre-10.json` *(témoin)* | Étape 10 | `0 %` | `0 %` | `0 %` | `0,0 %` | `0,0 u` vs `0,0 u` | `0,0 / 100` | Témoin négatif |
| `champion-palier1-14e.json` *(témoin)* | Étape 14e | `0 %` | `0 %` | `0 %` | `0,0 %` | `0,0 u` vs `0,0 u` | `0,0 / 100` | Témoin négatif |
| `champion-outils-palier3-18ab.json` *(témoin)* | Étape 17/18ab | `0 %` | `0 %` | `0 %` | `0,0 %` | `71,1 u` vs `11,8 u` | `0,0 / 100` | Témoin négatif |
| **[`champion-coop-palier4-18v2.json`](../genomes/champion-coop-palier4-18v2.json)** (`#1466141`, gén. `464`) | **`eu1c-poet / foret_v5`** | **`100 %` (`10/10`)** | **`0 %`** | **`0 %`** | **`100,0 %`** | **`132,0 u` vs `0,0 u`** | **`82,9 / 100`** | **VALIDÉ ✓** |
| Candidat `#10568507` *(gén. `438`)* | `eu4-p23-1 / aride` | `40 %` (`4/10`) | `0 %` | `0 %` | `100,0 %` | `65,6 u` vs `6,9 u` | `48,3 / 100` | Pré-émergence |
| Candidat `#1665065` *(gén. `600`)* | `eu1c-poet / savane_n0` | `40 %` (`4/10`) | `0 %` | `0 %` | `100,0 %` | `43,6 u` vs `0,0 u` | `43,4 / 100` | Pré-émergence |

**Analyse mécaniste et honnêteté scientifique sur [`genomes/champion-coop-palier4-18v2.json`](../genomes/champion-coop-palier4-18v2.json)** :
- `118` câbles actifs, `152` règles ABCD (V2.1), `2` neuromodulateurs internes, `capacite_memoire_rapide = 0,40` (V2.2), `11` modules protégés (V2.4), `0,0 %` tué par les prédateurs en `fuite` (`355,7 s`) ;
- câblage sensorimoteur spontané sur `Prehension` (`biais +0,537`, `entree droite → prehension +1,640`), `Impulsion` (`biais +2,606`), `Liaison` (`porteobjphys → liaison −0,111`), spectre vocal `VocalBande1/2` et mémoire rapide (`memoiregauche/droite → signalb`) ;
- **précision honnête importante** : cette validation à `100 %` (`82,9 / 100`) établit une **coopération synchronisée symétrique** sur objet lourd infracturable en solo (`100 %` duo, `0 %` solo, `0 %` partenaire figé, `132,0 u` mangées vs `0,0 u`), mais **pas encore une différenciation asymétrique de rôles** (ex. un porteur de levier + un pousseur ou appel vocal de recrutement à distance). De même, la **reconnaissance individuelle spatiale Palier 2 (Fast Weights OOD)** progresse (`Δd = +0,82 u` sur `eu4-p23-2/savane #15974046`, avec câblage spontané `objlourddroite → cri +2,47`, `memoiredroite → vocalbande2 +2,38`, `signatureproche2 → sortie droite −1,14`) mais reste sous le seuil strict `≥ 1,50 u`. En conséquence, le **record cumulatif `IG`** reste **`1 439 IG` (Palier 1)** jusqu'à ce qu'un même génome combine simultanément `P1 + P2 + P3 + P4`.

Commande de reproduction exacte (3 secondes sur tout PC) :
```bash
cargo run --release -p genofauna-lab -- palier4 --config config/etape18d-substrat-v2-complet.toml --genome genomes/champion-coop-palier4-18v2.json --graines 10
```

---

## 4. Méga-Run de nuit adaptatif (`meganuit18-20261227`) — Substrat V2 complet + Option A/B (`1 248` heures-îlots)

Campagne nocturne de `72 h` simulées × `4` nœuds grille (`1 152` h-îlots) + `72` itérations POET × `8` niches (`96` h-îlots) = **`1 248` heures-îlots** exécutée sur Google Cloud (`24 vCPUs Spot`, `0` préemption Spot, suppression vérifiée des 4 VM temporaires → `0 USD` résiduel, seul `genofauna-relais-public` conservé), amorcée conjointement avec nos **3 champions 100 % évolués** (`champion-palier1-14e` + `champion-outils-palier3-18ab` + `champion-coop-palier4-18v2`) et la pression sociale P2 renforcée (`config/etape18-nuit-adaptatif.toml`).

### 4.1 Bilan global (`5 / 5` énergie exacte)

| Nœud (`72 h` / `72` it.) | Config | Population finale | Complexité MODES moy. | Nouvelles innovations Bedau | Migrations reçues *(refusées)* | Adoption V2.1 / V2.2 / V2.3 / V2.4 | Énergie exacte |
|---|---|---:|---:|---:|---:|---|:---:|
| `eu1-p23-1` | `18d` complet | `979` | `276,2` | `43 818` | `1 684` (`0`) | `87–96 %` / `63–89 %` / `77–93 %` / `77–96 %` | **OK** |
| `eu1-p23-2` | `18-nuit` | `975` | `375,8` | `42 000` | `1 682` (`0`) | `90–96 %` / `76–93 %` / `86–93 %` / `86–96 %` | **OK** |
| `eu4-p23-1` | `18-nuit` | `765` | **`436,1`** | `41 411` | `1 706` (`0`) | `86–93 %` / `83–90 %` / `79–90 %` / `75–93 %` | **OK** |
| `eu4-p23-2` | `18-nuit` | `892` | `422,1` | `41 793` | `1 678` (`0`) | `86–94 %` / `69–88 %` / `83–93 %` / `83–94 %` | **OK** |
| `eu1c-poet` *(8 niches)* | `18-nuit` | `747` | **pic `870,1` *(record)*** | — | — | `83–95 %` / `51–89 %` / `60–92 %` / `62–95 %` | **OK** |
| **Total** | — | **`4 358`** | **record `870,1`** | **`169 022`** | **`6 750` (`0`)** | **Câbles maîtrisés `73–118`** | **`5 / 5` OK** |

### 4.2 Enseignements majeurs et intégrité anti-triche

1. **Nouveaux records absolus POET** : `max_complexite_eff = 870,1` (ancien record `753,7`) et **`max_im_bits = 1,019 bit`** (premier franchissement de `1,0 bit` d'information mutuelle en POET, ancien record `0,972 bit`).
2. **Confirmation indépendante du Palier 4 (coopération sur objet lourd OOD) sur la Grille** : `eu1-p23-2 / polaire #19484501` (gén. `1 424`) valide **`genofauna-lab palier4 --graines 10`** à **`100 %` duo, `0 %` solo, `0 %` partenaire figé, `100,0 %` chute d'ablation, `160,0 u` mangées vs `0,0 u` → `82,1 / 100 VALIDÉ ✓`** — prouvant que la coopération sur objet lourd émerge de manière reproductible dans un deuxième biome (`polaire`) et un second Méga-Run indépendant.
3. **Progression nette de la pré-émergence Palier 2 *Fast Weights* et validation de l'anti-triche OOD** :
   - Sur la grille, les 4 nœuds progressent tous en pré-émergence P2 (`P2 soc = 0,11` à `0,36`, `Δd = +0,24 u` sur `eu4-p23-1`, contre `0,00–0,07` sur `mega18v2`), et `eu1-p23-1` atteint `693 IG` (`survie 532,8 s = ×4,20`, `0 %` tuées, `+6,6 s` ablation plasticité).
   - En POET (`foret_v5 #2821638`, gén. `884`), un candidat atteint `Δd = +1,11 u` sur `10` graines (`+2,80 u` sur 4 graines, `L1 = 0,500`) et câble spontanément `obsissuevalence → memoirevalecrire0`, `fatigue → memoireporte` et `memoiregauche/droite → moteurs`, **mais notre ablation causale de `MemoireRapide` détecte honnêtement un biais réflexe direct sur `SignatureProche1` (`Δ_ablation = 6,35 u`, chute `0 %`) et refuse à juste titre la validation Palier 2**.
4. **Conclusion scientifique globale de l'Étape 18** :
   - **Substrat évolutif V2 (`18a–18d`) validé de bout en bout** sur `> 2 566` heures-îlots cumulées (`mega18ab` + `mega18v2` + `meganuit18`, `377 969` nouvelles innovations Bedau, `100 %` énergie exacte).
   - **Évolution arborescente confirmée** : 3 capacités distinctes sont désormais validées par pure évolution en généralisation OOD (**Palier 1 vocal `1 439 IG`**, **Palier 3 outils simples `100,0 / 100`**, **Palier 4 coopération sur objet lourd `82,9 / 100` et `82,1 / 100`**), tandis que le **Palier 2 spatial *Fast Weights* (`Δd ≥ 1,50 u` avec chute ablation `≥ 80 %`)** et la **réunion cumulative `P1 + P2 + P3 + P4` dans un génome unique** restent les objectifs prioritaires pour faire monter le record cumulatif officiel **`1 439 IG`**.

