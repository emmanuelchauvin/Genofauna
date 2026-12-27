# Genofauna — Roadmap

Version: December 27, 2026 *(post-Tier 1 strategic roadmap: **official 10-Tier Cognitive Scale `IG 0 → 10,000+`**, **Citizen Compute Grid** live, **Evolutionary Substrate V2** inserted at Step 18 before the upper-tier research program)*  
Creator: Emmanuel (vision & direction) — code authored with AI coding assistants  
*[Version française disponible dans docs/ROADMAP.fr.md](ROADMAP.fr.md)*

## 1. Strategic North Star

Genofauna aims to become **the richest open-ended artificial life and evolutionary intelligence simulation possible**, powered by a collaborative **Citizen Compute Grid (*Genofauna@Home*)** where thousands of enthusiasts pool idle compute to help 100% evolved creatures climb an **objective 10-Tier Cognitive Scale** (from reactive organisms all the way to the **Tier 9 — Proto-Human Horizon** North Star):
- **Measurable, causal, verifiable intelligence growth** with zero scripted behaviors (**Genofauna Index `IG 0 → 10,000+`**, logarithmic Richter/Elo-style difficulty scale);
- **Genuine genomic and neural complexification** without plateau or bloat;
- **Open-ended co-evolutionary ecology** (fauna ↔ flora ↔ living soil ↔ constructed niches ↔ distributed PBT/POET meta-evolution).

Agreed sequence:
1. **Match & surpass SOTA + reach Tier 1 through 100% pure evolution** (Steps 1–14 — **✅ Completed**).
2. **Build the Citizen Compute Grid foundation & `IG` scoring scale** (Step 15 — **✅ Completed**: persistent HTTPS relay, deterministic anti-cheat, `genofauna-lab score`, multi-OS lightweight worker, live web dashboard).
3. **Deliver the 3D overhaul, 1-click public client & community portal** connected live to the Grid (Step 16 — **✅ Completed**, live at [genofauna.com](https://genofauna.com)).
4. **Complete Tiers 2 & 3 with out-of-distribution (OOD) generalization tests & CPU SIMD** (Step 17 — **🔄 In progress**: `17a` SIMD done, `17b` Social Memory & `17c` Simple Tools under validation).
5. **Build the universal Evolutionary Substrate V2** (meta-plastic brain, unified combinatorial physics, continuous senses/vocals, GPU acceleration) and **conquer Tier 4** without adding further per-tier ad-hoc modules (Step 18 — see [`SUBSTRAT-V2.md`](SUBSTRAT-V2.md)).
6. **Run the upper-tier research program (Tiers 5 → 8)** on Substrate V2 + Citizen Compute Grid with mandatory OOD generalization tests (Step 19).
7. **Long-term horizon:** pursue the **Tier 9 (Proto-Human)** open research North Star, open a human-scale solo VR sanctuary, multi-generation domestication, and open virtual-world runtimes (Step 20).

Architecture:
- **Shared Core (`crates/genofauna-core`):** genome, CTRNN brain, physics, ecology, co-evolving flora & living soil, islands, and migrations — written once in pure Rust (zero I/O), strictly deterministic, compiled into a native library called by Unity.
- **Evolution Lab (`crates/genofauna-lab`):** headless CLI simulator running accelerated CPU evolution (`rayon`), PBT/POET meta-evolution (`meta`), inter-epoch tournaments (`tournoi`), causal signal playback (`playback`), official `IG` scoring (`score`), and Citizen Grid relay/worker nodes (`grille-relais`, `contribuer`).
- **C Bridge (`crates/genofauna-ffi`) & Unity 6.7 LTS (`unity/GenofaunaViewer`):** real-time 3D planet client (Cubed Sphere 6-face Globe, 96-parcel Planet, 100% UI Toolkit HUD, zoomable `Painter2D` CTRNN inspector, 3D turntable Champion Showcase, live Grid & 1-click Hall of Fame injection).

## 2. Core Principles

1. **Measurable and/or visual proof at the end of every step.** Every cognitive advance is validated via the `IG` cognitive thermometer, MODES telemetry, causal ablations, and inter-epoch tournaments.
2. **Strict bit-for-bit determinism.** Every simulation starts from a fixed seed (`ChaCha8Rng`). The same seed yields the exact same result whether run sequentially or in parallel (`rayon`).
3. **Measure before concluding.** Brain depth, active hidden neurons, combined faculties, toxin avoidance, pack hunting/ambush, causal communication (`CIC`), inter-epoch tournaments: everything is tracked quantitatively.
4. **Local-first, Grid-ready.** Every component runs efficiently on a standard PC (allocation-free hot paths in Rust, `rayon` parallelism) with clean interfaces (self-contained JSON exports, abstract migration queues) scaling smoothly to the distributed Citizen Grid.
5. **Exact energy conservation (`Energie(i64)`).** Zero energy created or lost to the millesimal — including during migrations, niche construction, seed dispersal (endozoochory), and distributed Grid exchanges.
6. **Universal combinatorial substrate & out-of-distribution (OOD) generalization.** Starting at Step 18 ([`SUBSTRAT-V2.md`](SUBSTRAT-V2.md)), stop adding ad-hoc modules or dedicated sensory channels per tier; favor minimal universal physical/cognitive laws and require **OOD generalization tests** (unseen objects, permuted signatures, novel layouts) in `genofauna-lab score` to distinguish genuine adaptive intelligence from narrow reflexes.

## 3. Milestone Overview

| Step | Status | Demo / Verified Proof |
| --- | :---: | --- |
| 1. Foundations | ✅ | Rust + Unity project builds; Unity loads the native Rust library |
| 2. Minimal 2D World | ✅ | Closed-energy 2D world with food, physics, and collisions running autonomously |
| 3. Hand-Wired Creature | ✅ | Hand-wired Braitenberg creature navigates toward food |
| 4. 2D Unity Replay Viewer | ✅ | Deterministic replay (`.gfrj`) inspection inside Unity |
| 5. Evolution & Stable Ecosystem (**Milestone 1**) | ✅ | Specialized prey and predators evolve and stably coexist (**8/8 over 40 h**, 0 reseeding, 0 omnivores) |
| 6. `2 × 2` Continent & Migrations (Local) | ✅ | 4 multi-biome islands, hybrid stepping-stone migrations, reservoir rebalancing, standalone JSON export |
| 7. Inner Life & Recurrent Memory | ✅ | **7a ✅**: hunger, fear, fatigue & stamina; **7b ✅**: multi-timescale recurrent CTRNN memory (evolvable $\tau_i$) validated over 140 h ([`PREUVES-ETAPE-7.md`](PREUVES-ETAPE-7.md)) |
| 8a. Real-Time Interactive 2D (Unity 6.7) | ✅ | Live FFI bridge in Unity 6.7 (180–209 FPS), inner-life + CTRNN inspector, Top 10 Champions & JSON bestiary ([`PREUVES-ETAPE-8a.md`](PREUVES-ETAPE-8a.md)) |
| 8b. 3D Planet & Deep Ecology (**Milestone 2**) | ✅ | Large 3D terrains, day/night & seasons, articulated 3D creatures (143–233 FPS), diverse flora + DeltaNet, shells/packs/calls, aquatic & amphibious life ([`Etape-8b.md`](Etape-8b.md)) |
| 9. *Cubed Sphere* Planet & Aerial Fauna | ✅ | **9a ✅**: Birds & 3D flight; **9b ✅**: 6-face Globe + 96-parcel Planet + PBR 3D rendering ([`Etape-9.md`](Etape-9.md), [`PREUVES-ETAPE-9.md`](PREUVES-ETAPE-9.md)) |
| 10. NEAT Speciation, 10c Cognition, PBT & Living Flora (**Milestone 3**) | ✅ | **10a/10b/10c ✅**: sexual NEAT reproduction, neuromodulation, camouflage, venom, olfaction, swarms, MODES ([`PREUVES-ETAPE-10.md`](PREUVES-ETAPE-10.md)); **PBT `genofauna-lab meta` ✅** (A/B `4/4` islands without crutches, ×4.2 carnivores, 101 species over 40 h); **Cognitive thermometer & 10c tournaments ✅**; **Living soil & co-evolving flora N1+N2 ✅** (overgrazing, carcass fertilizer, relative chemical defense, seeds & endozoochory) |
| 11. General Synaptic Plasticity (Neuromodulated Hebb on CTRNN) | ✅ | Neuromodulated Oja rule + homeostatic decay on CTRNN (`Genome::plasticite_hebb`, `Creature::neuromodulateur`), validated over **48 h** (`3/4` islands in MODES `progression`, `Δw = 0.052–0.070`, tournament `×3.20`, `333/333` Rust tests, [`Etape-11.md`](Etape-11.md), [`PREUVES-ETAPE-11.md`](PREUVES-ETAPE-11.md)) |
| 12. Physical Niche Construction: Caches, Nests & Objects | ✅ | `niche.rs` (exact `Energie(i64)` pickup/deposit, thermal nests/shelters, cache defense, juvenile parental care, harsh winters 12b) + major 3D Unity upgrade (`1024×1024`, wind, dense forest, polar ice, tall grass, 3D nests & animations); validated over **24 h** (`4/4` MODES `progression`, `40/40` nests, `3,636` deposits, `19.8%` carriers, record brain depth `5.49`, `337/337` Rust, `37/37` Unity, [`Etape-12.md`](Etape-12.md), [`PREUVES-ETAPE-12.md`](PREUVES-ETAPE-12.md)) |
| 13. Multi-Channel Communication, Proto-Language & Culture | ✅ | `culture.rs` (`SignalA/B`, `EcouteA/B`, `CapSignal`, aligned cultural imitation & anti-amnesia `DeltaNet` transfer 13b, `StatsProtoLangage`) + causal `genofauna-lab playback` test & SVG dictionaries; validated over **24 h** (`4/4` `progression`, `I(S;C) = 0.189 b` / peak `0.724 b`), **100 h continuous** (record complexity `94.1`, `τ = 61.9 s`, `96%` dialogue), **3-seed ablation**, and **causal playback** (`0.0%` 12b control vs. **`54%` / `CIC = 0.246 b`** in 13b, [`Etape-13.md`](Etape-13.md), [`PREUVES-ETAPE-13.md`](PREUVES-ETAPE-13.md)) |
| 14. Open-Ended SOTA Evolution, **Tier 1** & Grid Mode (Distributed / Cloud) | ✅ | **14a–14e ✅ & TIER 1 REACHED via 100% pure evolution**: modular/symmetric mutations, Bedau (`20/20`, `p < 10⁻⁵`), `N = 5` ablation (`19/20` MODES, `p = 2×10⁻⁵`), `100 h` tournaments (`0%` killed), HTTP+JSON & shared-folder Grid Mode, open-ended POET, bilateral stereo hearing 14e (`CIC ×3.25`), **GCP Mega-Run `640.7` simulated hours** (`24` vCPUs, `11,760` migrations, `622,257` Bedau innovations, peak complexity `753.7`, `5/5` exact energy), and 100% evolved champion [`genomes/champion-palier1-14e.json`](../genomes/champion-palier1-14e.json) (**`×5.92` survival**, **`CIC = 1.006 bit`**, `A/B diff = 98.8 pts`, `dir B = −0.093`, `359/359` Rust, [`Etape-14.md`](Etape-14.md), [`PREUVES-ETAPE-14.md`](PREUVES-ETAPE-14.md)) |
| 15. Citizen Compute Grid Foundation & `IG` Score (`0 → 10,000+`) | ✅ | **15a–15d ✅**: calibrated `genofauna-lab score` (`5a = 357`, `10c = 647`, `13b = 673`, `hand-crafted = 1,093`, **`champion-palier1-14e = 1,439 IG`**, plasticity ablation `+29.3 s`), secure persistent v2 relay (`--public --etat-dir`, `401`/`400`/`426`/`429`, `96` parcels, server-side anti-cheat `POST /soumettre-record`), native `ureq`/`rustls` HTTPS, 1-command worker `genofauna-lab contribuer` (`--cpu`, `--horaires`), live web dashboard (`GET /` + `/api/tableau-de-bord`), `2.76 MB` Windows worker kit & `€0/mo` GCP Always Free kit, `370/370` Rust ([`Etape-15.md`](Etape-15.md), [`PREUVES-ETAPE-15.md`](PREUVES-ETAPE-15.md), [`CITIZEN-GRID-GUIDE.md`](CITIZEN-GRID-GUIDE.md)) |
| 16. 3D Overhaul, 1-Click Public Client & Web Portal | ✅ | **16a–16d ✅**: stereo/Hebb/living-soil FFI + `gf_archipel_importer_genome_json` (exact energy), behavioral 3D layers (`SigA/B` waves, stereo crests, Hebb glow, pack arcs, thermal nest auras, living soil heatmap) + `ReglagesGraphiques3D`, **100% UI Toolkit migration** (`0` `OnGUI` in `Planete3D`) with zoomable `Painter2D` CTRNN inspector, `IG` gauge, 6-axis radar, interactive tutorial, **3D Turntable Champion Showcase**, live Grid + 1-click Hall of Fame injection + bundled worker, live portal [genofauna.com](https://genofauna.com) (vertical IG thermometer, 3D gallery, FR/EN, Light/Dark, CORS `OPTIONS`), standalone `Genofauna-Windows-x64.zip` (`~43.5 MB`), Linux/macOS/Inno Setup & release CI (`373/373` Rust, `39/39` Unity EditMode, [`Etape-16.md`](Etape-16.md), [`PREUVES-ETAPE-16.md`](PREUVES-ETAPE-16.md)) |
| 17. Tiers 2 & 3 (Social Memory, Simple Tools), OOD Generalization & CPU SIMD | 🔄 | **`17a` ✅** (AVX2/SSE2 SIMD + flat spatial grids, `×1.47` bit-exact), **`17b` & `17c` under validation** (`memoire_sociale.rs` + `outils.rs` bilateral stereo), `palier2`/`palier3` benchmarks augmented with **OOD anti-reflex generalization tests** ([`Etape-17.md`](Etape-17.md)) |
| 18. Evolutionary Substrate V2 (Meta-Plastic Brain, Combinatorial Physics, Continuous Senses), Tier 4 & GPU | ⏳ | Incremental 100% opt-in Substrate V2 ([`SUBSTRAT-V2.md`](SUBSTRAT-V2.md)): **`18a`** heterogeneous local plasticity (ABCD + eligibility traces + internal neuromodulation); **`18b`** internal *Fast Weights* + individual signatures (re-validating OOD **Tier 2 without hardcoded engine table**); **`18c`** unified combinatorial `ObjetPhysique` (mass, hardness, blocking, linking) + heavy cooperative objects unlocking **Tier 4** (`genofauna-lab palier4` role ablation); **`18d`** continuous vocal spectrum (3–4 bands), anti-bloat modularity, behavioral observation & GPU acceleration |
| 19. Upper-Tier Research Program: Tiers 5 → 8 (Cumulative Culture, Compositional Language, Chained Tools & ToM) | ⏳ | Driven by Substrate V2, planetary POET & the Citizen Compute Grid: **Tier 5** (cultural ratchet proven by ≥ 5-generation *cross-fostering*), then **exploratory open research** on **Tiers 6 → 8** (zero-shot compositional language, chained composite tools, Theory of Mind / active teaching) with mandatory OOD generalization tests |
| 20. Long-Term Horizon — Proto-Human North Star (Tier 9), VR & Virtual Worlds | ⏳ | Open long-term research quest (**Tier 9 `≥ 9,000 IG`**), human-scale solo VR sanctuary, multi-generation domestication, free runtime & open species catalog for games and virtual worlds |

---

## 4. Official 10-Tier Cognitive Scale — Genofauna Index (`IG 0 → 10,000+`)

To steer evolution scientifically and rally the **Citizen Compute Grid**, progress is measured on a **logarithmic Richter/Elo-style difficulty scale** from **`0` to `10,000+ IG`** (`1,000` points per tier: the thousands digit directly indicates the highest verified Tier).

### Measurement Principles (Strictly Agnostic & Anti-Cheat)
- **Zero points for bloat:** `IG` never rewards raw neuron count — only **reproducible causal behavioral tests** (`genofauna-lab score` / `palierN`).
- **Cheat-proof continuous progression within each band (`1,000 × k → 1,000 × k + 999`):**
  - **`+0` to `+500 pts`:** mastery and robustness of **Tier `k`** (e.g., `champion-palier1-14e.json` = **`1,439 IG`**);
  - **`+500` to `+999 pts`:** measurable pre-emergence of causal criteria for **Tier `k+1`**;
  - **Crossing `1,000 × (k+1)`:** unlocked solely by deterministic verification of the official `genofauna-lab palier(k+1)` test (impossible to cross a tier by saturating lower-tier metrics).
- **Empirical GCP Spot cost calibration:** grounded in the Dec 24, 2026 Mega-Run (`24` Spot vCPUs `c2d-highcpu-8` → `640.7` simulated hours for `~€3–4`, i.e. `~€0.005 / simulated hour` on the current CPU engine), adjusted for larger brains/objects at higher tiers and experimental iterations (`×3–5`). *Beyond Tier 5, figures are order-of-magnitude estimates (±10×).*

| Tier | `IG` Band *(log)* | Unique Cognitive Lock *(100% causal)* | Biological Archetype | Est. Compute *(sim. hours)* | Est. **GCP Spot Cost** *(current CPU)* | **Citizen Grid** Equivalent *(volunteer PCs, 8 h/night)* | Status |
|---|---:|---|---|---:|---:|---:|:---:|
| **0** | **`0 – 999`** | Ecological survival, individual memory (`CTRNN`), lifetime learning (`DeltaNet`/`Hebb`), nests | Insect / Fish | `10¹ – 10² h` | **`< €1`** | `1` PC × `1–2 h` | **✅ Reached** |
| **1** | **`1,000 – 1,999`** | **Causal multi-channel communication** (`CIC ≥ 0.30 b`, `SigA ≠ SigB`, stereo directionality) | Social Bird | `~10³ h` | **`~€5 – 20`** *(measured: `~€4` run)* | `1` PC × `2–3` nights | **✅ Reached** *(`1,439 IG` verified)* |
| **2** | **`2,000 – 2,999`** | **Social memory & individual recognition** *(distinguish reliable ally vs. cheater / kin)* | Social Rodent / Territorial Bird | `~10⁴ h` | **`~€80 – 300`** | `15` PCs × `2` wks | 🎯 Next Target |
| **3** | **`3,000 – 3,999`** | **Object manipulation & simple tool use** *(use 1 neutral object: break, block, reinforce)* | Otter / Octopus / Corvid | `~5×10⁴ – 10⁵ h` | **`~€500 – 2,500`** | `80` PCs × `1` mo | 🔭 |
| **4** | **`4,000 – 4,999`** | **Role-differentiated cooperation** *(chaser/interceptor/lookout — proven by ablation)* | Wolf / Orca / Chimpanzee | `~2×10⁵ – 10⁶ h` | **`~€3,000 – 20,000`** | `300` PCs × `2` mos | 🔭 |
| **5** | **`5,000 – 5,999`** | **Cumulative culture ("cultural ratchet")** *(improvement over ≥ 5 generations proven by cross-fostering)* | Cetacean / New Caledonian Crow | `~10⁶ – 5×10⁶ h` | **`~€20,000 – 150,000`** | `1,000` PCs × `3` mos | 🔭 |
| **6** | **`6,000 – 6,999`** | **Compositional language & displaced reference** *(combine 2 signals = novel meaning; refer to absent object)* | Advanced Primate / Grey Parrot | `~5×10⁶ – 3×10⁷ h` | **`~€150k – €1M`** | `3,000` PCs × `6` mos | 🔭 |
| **7** | **`7,000 – 7,999`** | **Chained composite tools & deferred planning** *(craft A to obtain B; anticipate future need)* | Early Hominin | `~3×10⁷ – 2×10⁸ h` | **`~€1M – €10M`** | `10,000` PCs × `1` yr | 🔭 |
| **8** | **`8,000 – 8,999`** | **Theory of Mind, active teaching & norms** *(deception based on another's line of sight, teaching juveniles)* | Late Hominid | `~2×10⁸ – 10⁹ h` | **`~€10M – €80M`** | `30,000` PCs × `1–2` yrs *(with GPU)* | 🔭 |
| **9** | **`9,000 – 10,000+`** | **★ Proto-Human Horizon** *(stable division of labor, exchange, cumulative technical & symbolic culture, coordinated settlement)* | **Proto-Human** *(North Star)* | `> 10⁹ h` | **`> €80M`** *(unfeasible solo cloud)* | **Global Grid + GPU + algo breakthroughs** | ★ Ultimate Horizon |

*(Key insight & scientific realism: compute alone does not unlock upper tiers without an expressive combinatorial substrate ([`SUBSTRAT-V2.md`](SUBSTRAT-V2.md)). We explicitly distinguish three regimes: **Tiers 0–4** are realistic evolutionary engineering targets with the current engine + Substrate V2 + Citizen Grid; **Tier 5** is an ambitious scientific milestone; **Tiers 6–9** are an open-ended long-term research program, not an engineering guarantee.)*

---

## 5. Step Details (Steps 11 to 20)

### Step 11 — General Synaptic Plasticity (Neuromodulated Hebb on CTRNN) *(✅ Completed)*
Move beyond fixed birth weights so creatures **learn motor, hunting, escape, and social behaviors within their lifetime** via evolvable neuromodulated Oja/Hebbian plasticity under metabolic cost, validated by long-run ablations and inter-epoch tournaments.

### Step 12 — Physical Niche Construction: Caches, Nests & Objects *(✅ Completed)*
Overcome the cognitive lock identified in SOTA (*JaxLife*) by letting fauna **physically modify their local environment**: food carrying and caching under exact `Energie(i64)`, thermal nests/shelters, cache protection, juvenile care, and harsh winter seasons.

### Step 13 — Multi-Channel Communication, Proto-Language & Emergent Culture *(✅ Completed)*
Evolve **collective and cultural intelligence** beyond scalar cries: multi-channel continuous `SignalA/B`, aligned cultural imitation & anti-amnesia `DeltaNet` transfer, causal playback testing (`genofauna-lab playback`), and emergent signal dictionaries.

### Step 14 — Open-Ended SOTA Evolution, Tier 1 & Distributed Grid Mode *(✅ Completed)*
Break single-PC limits through an asynchronous distributed Grid (HTTP+JSON & shared folder), open-ended POET/PBT meta-evolution, modular/symmetric mutations, bilateral stereo hearing (`14e`), Bedau open-endedness proofs, and reaching **Tier 1 (`1,439 IG`, `CIC = 1.006 bit`, `×5.92` survival)** via 100% pure evolution.

### Step 15 — Citizen Compute Grid Foundation (*Genofauna@Home*) & `IG` Score *(✅ Completed)*
Turn the private Grid into a **secure, persistent, anti-cheat public infrastructure**: HTTPS/TLS relay v2, salted bearer tokens, rate-limiting, atomic persistence, 96 planetary parcels, deterministic server-side `IG` score verification (`genofauna-lab score`), 1-command multi-OS worker (`genofauna-lab contribuer`), and live dashboard.

### Step 16 — 3D Overhaul, 1-Click Public Client & Web Portal *(✅ Completed)*
Connect Unity 6.7 LTS live to the Citizen Compute Grid with behavioral 3D rendering (`SigA/B` stereo waves, Hebb glow, pack links, thermal nests, living soil), 100% UI Toolkit HUD, zoomable `Painter2D` CTRNN inspector, 3D turntable Champion Showcase, 1-click Hall of Fame injection, standalone `Genofauna.exe` packaging, and the live portal at [genofauna.com](https://genofauna.com).

### Step 17 — Tiers 2 & 3 (Social Memory, Simple Tools), OOD Generalization & CPU SIMD *(🔄 In progress)*
**Goal:** boost per-PC simulation throughput while validating **Tiers 2 and 3** cleanly on the current opt-in building blocks, and introduce out-of-distribution (OOD) generalization controls:
- **`17a` — Bit-exact CPU SIMD (`✅`):** AVX2/SSE2 SoA granule filtering + flat spatial grids for vocal signals and cries (`×1.47` dense speedup, bit-for-bit identical fingerprints).
- **`17b` — Tier 2 (`2,000 – 2,999 IG`, under validation):** short-range individual recognition and social memory (`memoire_sociale.rs` + bilateral stereo), kleptoparasitism & ally cohesion dilemma, verified by `genofauna-lab palier2`.
- **`17c` — Tier 3 (`3,000 – 3,999 IG`, under validation):** neutral manipulable objects (`outils.rs` + bilateral stereo), verified by `genofauna-lab palier3`.
- **OOD Generalization Guard:** add unseen-signature / unseen-object generalization checks to `palier2` and `palier3` so narrow fixed reflexes cannot game `IG`.

### Step 18 — Evolutionary Substrate V2, Tier 4 & GPU Acceleration *(⏳ Next)*
**Goal:** replace per-tier ad-hoc modules with a **minimal, universal, combinatorial substrate** ([`SUBSTRAT-V2.md`](SUBSTRAT-V2.md)) — 100% opt-in, exact `Energie(i64)`, bit-exact deterministic — that makes Tiers 4 → 8 physically and cognitively reachable without scripting a single behavior:
- **`18a` (V2.1 — Meta-plastic brain):** per-synapse/per-target heterogeneous plasticity (ABCD local rules + eligibility traces $e_{ij}$ for delayed credit assignment) and internal brain-driven neuromodulators.
- **`18b` (V2.2 — *Fast Weights* & individual signatures):** compact L1-resident differentiable associative memory (`4–8` slots) + perceivable individual signatures, re-validating **OOD Tier 2 without the hardcoded engine table** of `memoire_sociale.rs`.
- **`18c` (V2.3 — Unified combinatorial physics & Tier 4 `4,000 – 4,999 IG`):** unify manipulable items into `ObjetPhysique` (mass, hardness/fracture, true body-blocking, exact `Energie(i64)`, linking/insulation) with 3 generic actions (`Prehension`, `Impulsion`, `Liaison`); heavy objects impossible to move alone naturally unlock **Tier 4** role-differentiated cooperation (`genofauna-lab palier4` causal role ablation).
- **`18d` (V2.4 — Continuous vocals, anti-bloat modularity & GPU):** 3–4-band continuous stereo vocal spectrum, protected brain modules with evolvable per-module mutation rates, behavioral observation inputs, and GPU acceleration of hot kernels (`×5–×30` per volunteer PC).

### Step 19 — Upper-Tier Research Program: Tiers 5 → 8 *(⏳ Planned — Research)*
**Goal:** collectively explore the upper cognitive tiers on **Substrate V2**, planetary-scale POET co-evolution, and the **Citizen Compute Grid**, with mandatory OOD generalization tests:
- **Tier 5 (`5,000 – 5,999 IG` — scientific milestone):** cumulative culture ("cultural ratchet") proven by ≥ 5-generation *cross-fostering*.
- **Tier 6 (`6,000 – 6,999 IG` — open research):** compositional language (*zero-shot* generalization of novel signal combinations) and displaced spatial/temporal reference.
- **Tier 7 (`7,000 – 7,999 IG` — open research):** composite chained tool assembly (crafting A to obtain B) and deferred multi-step planning.
- **Tier 8 (`8,000 – 8,999 IG` — open research):** elementary Theory of Mind (deception conditioned on another's line of sight), costly active teaching to juveniles, and social norms.

### Step 20 — Long-Term Horizon: Proto-Human North Star (Tier 9), VR Sanctuary & Virtual Worlds *(⏳ Horizon)*
- **North Star — Tier 9 (`9,000 – 10,000+ IG`):** open-ended long-term research quest for minimal emergent proto-civilization (stable division of labor, exchange/sharing, cumulative technical & symbolic knowledge, coordinated territorial settlement).
- **Solo VR Sanctuary:** human-scale virtual reality encounters (OpenXR) with reigning champions from the Citizen Compute Grid.
- **Domestication & Virtual Worlds:** human-guided lineage selection, individual memory of humans, free Unity/Unreal runtimes, and an open species catalog for games and virtual worlds.
