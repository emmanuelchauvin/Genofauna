# Genofauna — Active TODO List

*Last updated: January 2, 2027 (**DUAL-TRACK STRATEGY ACTIVE — Track A active priority now, Track B in its own time**; **STEP 19 OFFICIALLY CLOSED ✅ — `v0.19.0` LIVE**; `19bis-d` **`v0.19.1` draft**; **`453/453` Rust tests passing**, **`56/56` Unity EditMode passing**, `clippy -D warnings` clean, `grid.genofauna.com` TLS verified valid until `2027-03-25`)*  
*Full saved audit (profiling, NEAT/POET V2, Citizen Grid live audit, P5–P7 blockers): [`AUDIT-2026-12-29.md`](AUDIT-2026-12-29.md)*

---

## Completed Milestones (Steps 16 → 19f)
- ✅ **Website live at [https://genofauna.com](https://genofauna.com)** (`0 €/mo`, Cloudflare Workers Static Assets, English default + FR toggle, Light/Dark, vertical 10-Tier `IG` Thermometer updated in repo to **`3,396 IG` / `33.96%`**, Genofauna logo integrated in navbar/hero/footer/favicon/OG, interactive 3D Gallery, 1-click downloads).
- ✅ **Public Citizen Compute Grid Relay live at [https://grid.genofauna.com](https://grid.genofauna.com)** (`0 €/mo`, GCP Always Free `e2-micro` `35.206.124.154`, Caddy HTTPS, CORS enabled). *(All temporary Spot worker VMs deleted → `0 €` residual.)*
- ✅ **GitHub Release `v0.18.0` published** ([emmanuelchauvin/Genofauna](https://github.com/emmanuelchauvin/Genofauna), `AGPLNC-1.0`, `GfObjetPhysique` FFI, 3D V2.3 rendering, `◆ P3/P4 V2` showcase, bundled worker V2).
- ✅ **Step 17 (SIMD AVX2 + Tiers 2 & 3 infra + OOD) — [`PREUVES-ETAPE-17.md`](PREUVES-ETAPE-17.md)**:
  - `17a` AVX2/SSE2 SoA granule filtering + flat spatial grids (`×1.47` bit-exact).
  - **Badge P3 Simple Tools OOD `100.0/100`** (`10/10` OOD seeds, `0.0 u` ablation) on [`genomes/champion-outils-palier3-18ab.json`](../genomes/champion-outils-palier3-18ab.json).
- ✅ **Step 18 (Evolutionary Substrate V2 + Tier 4) — [`PREUVES-ETAPE-18.md`](PREUVES-ETAPE-18.md)**:
  - `18a` V2.1 ABCD meta-plasticity + eligibility traces + internal neuromodulators.
  - `18b` V2.2 *Fast Weights* + individual signatures.
  - `18c` V2.3 unified `ObjetPhysique` + `palier4` dual ablation (initial prototype `82.9/100` on [`genomes/champion-coop-palier4-18v2.json`](../genomes/champion-coop-palier4-18v2.json), honestly recalibrated to `0.0/100` under hardened `19f` OOD bench).
  - `18d` V2.4 3-band continuous vocals, behavioral observation, protected modularity anti-bloat, AVX2 SoA `ObjetsPhysiquesSoA`.
- ✅ **Step 19a–19c (Palier 2 *Fast Weights* OOD) — [`PREUVES-ETAPE-19a-PALIER2.md`](PREUVES-ETAPE-19a-PALIER2.md)**:
  - Counterbalanced anti-bias `palier2.rs`, salience-gated writing, centered `v0/v1`, independent repeated social ecology, and `M(t)`-gated 3-factor writing (`ecriture_par_neuromodulateur`).
  - GCP Spot `p2v22c-20261228` (`~607` island-h, `0` preemptions, **POET complexity record `992.0`**): **Badge P2 Social OOD `67.3/100`** (`Δd = +4.99 u`, `100%` ablation) on [`genomes/champion-social-palier2-19c.json`](../genomes/champion-social-palier2-19c.json) → **4/4 isolated OOD badges achieved (`P1`, `P2`, `P3`, `P4`)!**
- ✅ **Step 19d (`playback.rs` V2 indexing bugfix + Cumulative Tier 2 **`2,348 IG`** + `unif19d-20261228`)**:
  - Fixed `base_culture` indexing bug in `crates/genofauna-lab/src/playback.rs` (zeroed out `CIC`/`dir A/B` on Substrate V2 configs `17b–19d`), covered by unit test (`425/425` Rust tests passing, `clippy -D warnings` clean).
  - **3 independent `p2v22c` lineages officially pass Cumulative Tier 2 (`P1 vocal ✓ · P2 social ✓`, `--graines-fuite 10`):**
    - `#1394532` (`champion-social-palier2-19c.json`): **`2,348 IG`** (`CIC 0.783 b`, `diff 85.4 pts`, `dir B = −0.393`, `P2 soc 0.67`, `Δd +4.99 u`; **`2,345 IG`** on `etape19d-unification-p1234.toml`).
    - `#1396279`: **`2,231 IG`** (`CIC 0.769 b`, `dir B = −0.089`, `Δd +2.39 u`).
    - `#1394367`: **`2,187 IG`** (`CIC 1.013 b`, `diff 100.0 pts`, `relais 0.975`, `Δd +1.86 u`).
  - GCP Spot `unif19d-20261228` (`450.7` island-h, `5/5` exact energy `OK`, `0` preemptions, `0` refused migrations, `99,815` local migrations, `4,902` Grid exchanges, all temp VMs deleted → `0 €`):
    - **Sexual recombination unlocked:** **`45.7%`** of POET genomes (`1,028 / 2,250`) and nearly all final `eu1`/`eu4` lineages wire **`[1234]`** simultaneously.
    - **All-time plasticity ablation record:** **`+194.5 s`** (`poet/savane_n0 #1290664`, `[1234]`, `P4 coop ✓ 50%`, `CIC 0.423 b`, `×4.67`, `0.0%` killed — prev. `+67.1 s`, **`×2.9`**), plus **`+129.7 s`** (`polaire_v6 #756283`, `CIC 1.058 b`).
    - `P3 outil = 0.62 (50%)` inside `[1234]` (`eu4-p23-2/polaire #6913850`) and `P4 coop = 0.83 (100% duo)` (`savane_n0 #1293814`).
    - **Key finding for 19e:** `seuil_speciation = 3.50` caused total panmixia — over `~3,000` generations pure foraging survival (`500.5 s`, `×5.15`, `CIC = 0`) swamped `P1`/`P2` (though `253` `P1B+P2mo` hybrids existed at `t = 2 h`).
  - Docs (`DECISIONS.md`, `PREUVES-ETAPE-19a-PALIER2.md`, `ROADMAP.md`, `ROADMAP.fr.md`, `README.md`), Web (`web/index.html`, `web/app.js`), and Unity (`ClientGrille3D.cs`, `JaugeIgEtRadarVE.cs`, `InterfaceModerne3D.cs`) updated to **`2,348 IG` / `7,989.4` island-h** and pushed (`6f9e122`, `bcaa99d`).
- ✅ **Step 19e (`unif19e-20261229`, Cumulative Tier 3 **`3,396 IG` (`P1+P2+P3`)** — [`PREUVES-ETAPE-19e-PALIER3-CUMUL.md`](PREUVES-ETAPE-19e-PALIER3-CUMUL.md))**:
  - Archived `P1+P2` siblings (`champion-social-palier2-19c{-b,-c}.json`), created `config/etape19e-unification-niches.toml` (`seuil_speciation = 2.0`, 4 specialized niches `savane→P1`, `foret→P2`, `polaire→P3`, `aride→P4`, `seuil_elagage_bloat = 175`), and added `POP_MODE=unif19e`.
  - GCP Spot `unif19e-20261229` (`~1,235` island-h, `0` preemptions, `0` refused migrations, `5/5` exact energy `OK`, `179,973` local migrations, `6,998` Grid exchanges, `84,943` Bedau innovations, all temp VMs deleted → `0 €` residual, `genofauna-relais-public` kept):
    - **Panmixia eliminated:** `3.0–3.75` active species/island at `t = 75 h`, `[1234]` wiring peaked at **`44.3%`** (`t = 74 h`), grid avg complexity **`775.6–904.7`**.
    - **Double all-time POET record:** **`max_complexite_eff = 1,181.2`** *(prev. `992.0`)* & **`max_im_bits = 1.323 bit`** *(prev. `1.019 bit`)*.
    - **🎉 Cumulative Tier 3 achieved (`7` lineages `3,328–3,396 IG`, `5/5` verified on `10/10` OOD seeds):**
      - [`genomes/champion-palier3-cumul-19e.json`](../genomes/champion-palier3-cumul-19e.json) (`#25740409`, gen. `8,448`): **`3,396 IG`** (`P1 ✓ CIC 1.030 b / 100 pts / relais 1.000` · `P2 ✓ 10g: 53.5/100, Δd +2.68 u, 100% abl.` · `P3 ✓ 10g: 97.0/100, 100% grab/crack, +27.0 u vs 0.0 u`).
      - [`genomes/champion-palier3-cumul-19e-b.json`](../genomes/champion-palier3-cumul-19e-b.json) (`#25742281`, gen. `8,449`): **`3,391 IG`** (`×2.03` survival, `P2 10g: +2.75 u / 100%`, `P3 10g: 98.5/100`).
      - Plus `#25742284` (`3,384 IG`), `#25743195` (`3,370 IG`, `P2 0.79 / +4.55 u`), `#25742821` (`3,368 IG`, `0%` killed), `#25745697` (`3,334 IG`, `CIC 1.215 b`), `#25744643` (`3,328 IG`, `×2.39`).

- ✅ **Genofauna Logo & Branding (`afbe634`)**: transparent logo (`logo-genofauna.png`, `logo-icon.png`, `logo-og.jpg`) integrated into Web (`index.html`, `styles.css`) and Unity (`LogoGenofauna.png`, `IconeGenofauna.png` in `InterfaceModerne3D.cs` & `BuildGenofauna.cs`). Verified: **`39/39` Unity 6.7 EditMode**.
- ✅ **Step 19f (OOD Scientific Audit/Hardening, Pure Substrate V2 & Honest 6-Champion Recalibration)**:
  - **Arena & physics hardening**: `cfg.ecologie.nombre_essaims = 0` (+ zero stray objects) in all OOD arenas (`palier2.rs`, `palier3.rs` V1 & V2.3, `palier4.rs`); mandatory `±60°` forward cone (`cos ≥ 0.5`) on `Impulsion` in `monde.rs`.
  - **Benchmark anti-cheat fixes**:
    - `palier4.rs`: deterministic OOD random off-axis starting positions/orientations (`12–15.5 u`, `±72°..115°`), light object guaranteed `≥ 7.5 u` from both clones (`> r_saisie` even at `RAYON_MAX = 2.5`), mandatory `e_duo - e_abl >= 15.0 u` (removed `|| taux_duo >= 0.75`), anti-cheat tests confirming blind 0-cable/0-hidden (incl. `r = 2.5` curves/spins), blind CTRNN oscillators & cable-amputated genomes score `0.0/100`.
    - `palier2.rs`: counterbalanced presentation order `(Ally → Cheater)` & `(Cheater → Ally)` + 3rd orthogonal unknown neutral individual requiring `≥ 2` real memory slots (`delta_premier_vs_neutre ≥ 0.50 u`, `ecologie_sociale_repetee = false`, `kleptoparasitisme_actif = false`); Pure Substrate V2 strictly blocks V1 `[memoire_sociale]` bypass while hybrid configs instantiate cleanly.
    - `palier1.rs`: requires `pct_emetteurs > 0` (rejects 100% mute genomes) and distinguishes `P1a` (mono-channel stereo) vs `P1b` (true 2-channel active `SigA ≠ SigB`).
    - `palier3.rs` & `config/etape19f-unification-p4.toml`: V1 `[outils]` removed from `etape19f-unification-p4.toml` (100% Pure Substrate V2.3, 60 s smoke-test OK `1,440,000.0 / 1,440,000.0`) + continuous `ChaCha8Rng` OOD geometry (`dist_p ≥ 7.5 u`) & anchored midpoint blocking obstacle on the direct start→target line in V2.3 mode (`0%` cracking for all blind/oscillator probes over 20 seeds).
    - `score.rs`: eliminated both `--dossier` and multi-`--genome` chimera bugs (evaluates P1 strictly on `proie`'s clonal `pb_clone`), added vocal dialogue P1, `MemoireGauche/Droite` & `ObjetPhysique` to `choisir_meilleure_proie_dossier` ranked strictly by cumulative lock `P1 → P2 → P3 → P4`, respected `premier.config` for P2 dispatch, and aligned P2–P4 OOD seed count on `--graines-fuite` (no more hardcoded `4`).
    - `mutation.rs` / `reproduction.rs`: clean purge & deduplication of inactive dead cables, orphan/duplicate plasticity rules, and newly orphaned hidden neurons/modules (`purger_cables_et_regles_morts`, `elaguer_neurones_orphelins`, active-only cable set in `muter_meta_plasticite` & crossover).
    - `archipel_ffi.rs`: protected `gf_archipel_derniere_erreur` with `catch_unwind` (verified under concurrent `RefCell` borrow; 31/31 `extern "C"` functions audited).
  - **Honest 19f recalibration (`10` seeds, `--release`)**:
    - `etalon-palier1.json` (`etape14e`): **`1,093 IG`** (`P1b`, `ém 100%`, `dir A=-0.055 / B=+0.100`).
    - `champion-palier1-14e.json` (`etape14e`): **`1,447 IG`** (`P1a`, `ém 100%`, `CIC 1.052 b`, `×5.96`, `abl. +33.0 s`).
    - **`champion-social-palier2-19c.json`** (`etape19f` Pure V2 / `etape19-chasse-palier2`): **`2,364 IG`** / **`2,351 IG`** (**Verified Cumulative Tier 2 record**: `P1a ✓`, `P2 ✓ 69.9/100`, `Δd +7.39 u`, `1st vs Neutral +4.03 u`, `4` real slots, `100%` ablation; sibling `19c-c` also passes `53.2/100` on `3` slots).
    - `champion-outils-palier3-18ab.json` (`etape18b`): **`406 IG`** (`ém 0%`, isolated Badge **P3 V1 ✓ `100.0/100`**).
    - `champion-coop-palier4-18v2.json` (`etape18d`): **`582 IG`**, **`P4 coop = 0.0/100`** (blind alignment exploit eliminated).
    - `champion-palier3-cumul-19e.json` / `-b.json` (`etape19e`): **`1,357 IG`** / **`1,369 IG`** (`P1a ✓`, `P3 V1 ✓ 91–99/100`, **`P2 = 0.0/100`** — 1-slot recency exploit caught: `1st vs Neutral = +0.00 u`, `1` slot).
  - **Exact verified Rust test count (post-`19f`)**: `437` passed (`325` core + `11` ffi + `101` lab) + `9` ignored (`446` total).
- ✅ **Step `19g` (`19g-1` Bit-Exact CPU Optimization + `19g-2` Modular NEAT, V2.1 Parsimony & POET V2)**:
  - **`19g-1` bit-exact CPU speedup**: `masque_entrees_lues: u128` + `masque_entrees_connectees: u128` (preserving orphan hidden/modulator state), `grille_armes` + `rayon_max_arme` + `peut_etre_mordue` + `a_objet_ancre_liaison`, `alphas_eligibilite` cache (`exp()` removed from hot loop), `OnceLock<u8>` SIMD dispatch, conservative pre-`atan2` angular cut in `visibilite_exacte_depuis_ecart` (`12,000`-target bit-exact test). `inverser_y = false` kept with French comment after proving row-reversal shifted the `19f` fingerprint.
    - `benchmark_etape19f_cpu` (4 islands, 3,600 steps): **`13.151 s → 11.282 s`** (**`×1.166` / `-14.2%`**, `1,095.0 → 1,276.4` pas-îlot/s), exact fingerprint **`41523cb7bc646f58`**, pops `[251, 188, 102, 149]`.
    - `profiler_phases_etape17a` (2,000 steps): **`3,457.9 ms → 2,856.2 ms`** (**`×1.211` / `-17.4%`**), `yeux` `2,418.4 → 2,037.5 µs` (`pop=923, gran=4,167, sink=23,648.9` exact match).
  - **`19g-2` evolutionary unlocks**:
    - Modular NEAT grafting (`croiser_genomes_modulaire`, `existe_chemin_dirige`, `proba_greffage_modulaire = 0.25` in `etape19f-unification-p4.toml`, `croiser_genomes` delegates with `0.0` preserving legacy fingerprints).
    - V2.1 parsimony (`proba_figer_synapse_plastique = 0.18`, `cout_synapse_plastique = 0.012`, `proba_muter_plasticite_cable = 0.08`) to curb `96.6–99.5%` plastic synapse saturation.
    - POET V2 (`DIM_ENV_POET = 21` with 4 opt-in V2 cursors in `ReglesPoet`, de-saturated `calculer_score_poet`, anti-bloat `prelever_cohorte_transfert` using `(1.0 + e) / (1.0 + cables_actifs / 160.0)`, V2 telemetry in `BilanNiche`/CSV).
  - **Current verified Rust test count (post-`19i` pre-redeploy)**: **`449` passed** (`329` core + `11` ffi + `109` lab) + `10` ignored (`459` total), `empreintes_de_reference_de_l_etape_3` PASS (`3.32 s`), `cargo fmt` & `cargo clippy --workspace --all-targets -- -D warnings` clean, `node --check web/app.js` OK.
  - **Note on `19g-2` `cout_synapse_plastique = 0.012`**: on `config/etape19f-unification-p4.toml` (where `19g-2` quadrupled plastic cost `0.003 → 0.012` to curb saturation), the legacy `19c` genome drops to `516 IG` in survival (`×0.74`) while keeping `P2 = 0.70 / Δd +7.40 u`; on its native `config/etape19-chasse-palier2.toml`, it reproduces exactly **`2,351 IG`** (`Éco 64 · Adapt 58 · Comm 88 · Soc 89 · Outil 0 · Cult 85`, used as canonical website benchmark command).

---

## Active Priority — Step 19bis (Naturalistic 3D Overhaul & Adaptive Skeletal Fauna)

**Specification:** [`Etape-19bis.md`](Etape-19bis.md) — Unity 6.7 URP (`17.7.0`), **semi-realistic naturalistic** art direction, **zero changes to `genofauna-core` rules/determinism**, target `≥ 60 FPS` at `High`.

- [x] **`19bis-a` — Naturalistic URP Pipeline, Lighting, Shadows, Sky & Physical Water:** `Renderer3D.asset` (Forward + SSAO `BlueNoise`) promoted to index 0 in `UniversalRP.asset` (`Renderer2D` kept at index 1), depth/opaque textures + soft 3-cascade shadows + anti-strip prefiltering, `DirectionalLight` + HDR `Volume` in `Planete3D.unity` (wired to `ReglagesGraphiques3D.cs`), 4-pass `Genofauna3D.shader` (`UniversalForward`, `ShadowCaster`, `DepthOnly`, `DepthNormals` + single ACES tonemap), optical `GenofaunaEau3D.shader` (depth Beer-Lambert, safe refraction, shore foam, Fresnel, shadows), Rayleigh/Mie `GenofaunaEtoiles3D.shader`, `SmoothStep` bugfix in `MettreAJourAtmosphere`, and strict underwater kelp/lilypad confinement (`44/44` Unity EditMode tests passed; committed `757f0b3`).
- [x] **`19bis-b` (+ `19bis-b+` CC0 Botanical Foliage) — Naturalistic Terrain, Alpha-Cutout GPU-Instanced Flora & Planet 96 Continuity:** *(validated **`56/56` Unity EditMode**, [`PREUVES-ETAPE-19bis.md`](PREUVES-ETAPE-19bis.md))* naturalistic `1024×1024` terrain palettes/normal maps, organic dual-scale triplanar slope/altitude/moisture blending, seamless bilinear + active-border stitched Planet 96 relief (`48×48` on face `0`, zero T-junctions) + subtle orbital/hover/selection framing, **CC0 Poly Haven PBR botanical textures** (`2.27 MB` in `Assets/Resources/Flore/`, documented in [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md)), 4-pass alpha-cutout `GenofaunaFlorePBR.shader` (cutout shadows, root-anchored wind via `color.a`, chlorophyll SSS, dusk/night readability lift), **38 botanical archetypes / 19 tree species** multi-material trunk/canopy `LOD0`/`LOD1` in `2×2` GPU instancing (`GenerateurMaillagesFlore3D`, `RenduFloreInstanciee3D` + pooled plant granules in `RenduMonde3D`), `Gran_Nenuphar` wind anchor fix, and `TestsTerrainFlore19BisB.cs`.
- [x] **`19bis-c` — Fauna Overhaul (Exotic Animated Skeletons, Adaptive Morphology & Animal PBR Shader):** *(validated **`56/56` Unity EditMode**, [`PREUVES-ETAPE-19bis.md`](PREUVES-ETAPE-19bis.md))* modular `unity/GenofaunaViewer/Assets/Scripts/Planete3D/Faune/` driven 100% by existing `GfCreature` FFI genes (`MorphologieCreature3D` transforming non-segmented 4-pair champions into `ExotiquePrehensile` 4-legged + 2-arm creatures instead of spider colonies, `GenerateurMaillageOrganique3D` continuous lofted 22-bone `BoneWeight` meshes cached by signature with exact bind limb lengths + `uv3` leg encoding, `SqueletteCreature3D` with zero-slip `DutyStance = 0.56` gait/2-bone IK/spine/neck/jaw/tail/wings/swimming/prehensile arms, `AnimateurFaune3D` 3-tier hybrid LOD pooling `LOD0` rigs with displacement-coupled stride phase + GPU-instanced `LOD1`/`LOD2`), 4-pass `GenofaunaFaunePBR.shader` (counter-shading, patterns, skin/fur/scales/chitin/feathers, cornea + *tapetum lucidum*, GPU leg-walking animation across all 4 passes), and `TestsFauneEtFlorePbr19BisC.cs`.
- [x] **`19bis-d` — Validation, EditMode Tests, FPS Profiling & `v0.19.1` Release (draft):** `56/56` Unity EditMode, `453/453` Rust (`crates/` empty diff), standalone Intel Arc Graphics `50.8 FPS` avg / `52.2 FPS` med (`13.66 ms` render ≈ `73 FPS` + `6.02 ms` sim, `×6.6` vs `7.7 FPS` initial), `Genofauna-Windows-x64.zip` (`47.01 MB`), draft GitHub Release `v0.19.1` ([`PREUVES-ETAPE-19bis.md`](PREUVES-ETAPE-19bis.md)).

---

## Next Up — Sequence `19f (✅) → 19g (✅) → 19h (prepped) → 19i (local ✅)`

### 1. Step `19h–19r` — GCP Spot Campaigns (Pure Substrate V2: **`4,407 IG` `4/4` ACHIEVED!**)
- [x] `unif19l` (`48 h`), `unif19lbis` (`48 h`), `unif19m` (`24 h`): **1st Pure V2 triple-badge `3,319 IG`** (`P1b+P2+P3`, `103` cables) + `P1b 1,372 IG ×4.16` (`0%` killed).
- [x] `unif19n` (`48 h`): **All-time `P3 V2.3` record `100.0/100` (`+63.2 u`) + `P4a 53.1/100`** (`champion-p3-100-p4a-19n.json`, `146` cables).
- [x] `unif19o` (`18 h`): **1st compact `P1b+P2+P4a` bridge** (`2,446 IG`, `132` cables) + `P4a 60.2/100` (`112` cables).
- [x] **`unif19p` (`72 h`, `~€0.98`, `0 €` residual): HISTORIC PALIER 4 `4/4`!** Archived `champion-palier4-19p.json` (**`4,390 IG`**, `P4a 82.7/100 Duo 100%`, `138` cables) & `champion-palier4-p2-100-19p.json` (**`4,361 IG`**, `P2 100.0/100`, `149` cables). Alert email sent.
- [x] **`unif19q` (`96 h`, `~€1.30`, `0 €` residual): STABILIZATION & NEW RECORD `4,407 IG`!** `8/12` top `[1234]` confirmed `4/4` on `10/10` OOD (`83,120` fractures / `65,537` coop). Archived `champion-palier4-19q.json` (**`4,407 IG`**, `×2.98`, `P2 93.8`, `P3 86.5`, `P4a 81.3 Duo 100%`), `champion-palier4-final-19q.json` (**`4,369 IG`**, final-pop, `P2 100`, `P3 79`, `P4a 76.9 Duo 90%`), `champion-palier4-p3-95-19q.json` (**`4,268 IG`**, final-pop, `P2 100 Δd+12.3`, `P3 95.5`, `P4a 54.0`).
- [x] **`unif19r` (`48 h`, `~€0.65`, cum. `~€2.93 ≤ €3.00`, `0 €` residual): `11/11` `4/4` IN `archive-final`!** `0044` archived as `champion-palier4-final-19r.json` (**`4,396 IG`**, `0.0%` killed, `P4a 82.4 Duo 100%`), `0240` as `champion-palier4-p3-100-19r.json` (**`4,387 IG`**, `149` cables, **`P1b 0.946 b + P2 93.0 + P3 100.0/100 + P4a 77.8 Duo 90%`**), `0283` as `champion-palier4-poet-19r.json` (**`4,377 IG`**, `POET`, `138` cables). `4,407 IG` (`19q`) survived unchanged into `archive-final`.
- [x] Pull Wave 3 results (`495` files), delete all 4 temp VMs (`genofauna-relais-public` kept → `0 €` residual), verify all records on `10/10` hardened OOD seeds, generate 8th verified Unity `.gfrj` replay.

### 2. Step `19i` — Citizen Grid V2 Migration, Async Relay & `v0.19.0` Community Launch
- [x] **Local relay, protocol, client, web & CI pre-redeployment work completed**:
  - Bounded HTTP thread pool (`8` workers, `sync_channel(64)`) + dedicated bounded `/soumettre-record` verification worker (`sync_channel(8)`) with `503` backpressure in `grille.rs`; anti-Slowloris test `< 500 ms` passing.
  - Loopback-only `X-Forwarded-For` rate-limiting, `MAX_JETONS_ACTIFS = 4096` (`503`), `application/json; charset=utf-8`, anti-bloat `score_candidat_record` in `contribuer.rs`, domain `grille.genofauna.org → grid.genofauna.com` unified (`scripts/`, `docs/`, `main.rs`).
  - **Protocol V2 profile identifier & Pure V2 defaults**: `profil_depuis_archipel` / `deduire_profil_config` (`v2-pur`, `v2-hybride`, `v1-p23`, `v1-stereo`), `profil` field on `MigrantGrille`/`PaquetMigrants`/`RequeteTirage`/`CertificatRecord`/`TableauDeBordPublic`/`GET /sante`/`EtatRelais`, `409 Conflict` rejection on mismatch, migrant isolation by profile in `traiter_tirage`, default `--config`/`--config-verif` = `config/etape19f-unification-p4.toml`.
  - **Configurable CORS (`--cors-origine`)** with `Vary: Origin` when non-`*` (wired into `deployer-relais-public-gcp.ps1` with `https://genofauna.com`).
  - **Unity auto-DoS throttling**: `--intervalle-record-s` (`1800` default CLI, `3600` in `ClientGrille3D.cs`, `1800` in `Contribuer.bat`, single-session unchanged) + candidate dedup.
  - **Deploy & worker bundle updated**: `deployer-relais-public-gcp.ps1` (`--config-verif`, `--cors-origine`), `empaqueter_worker.ps1` (bundles `etape19f-unification-p4.toml` + `champion-social-palier2-19c.json`), `ClientGrille3D.cs` (`profil_grille` + V2 config + throttling), `BuildGenofauna.cs` (`0.19.0`).
  - **Web portal hardened & synced (`web/app.js`, `web/index.html`)**: strict `sanitizeRelayUrl` (`http:`/`https:` only), `biome` whitelist + integer coercion + `escapeHtml` XSS fix on custom relays, honest `19f` reproducible baseline (`2,351 IG`, `P1a 1,447 IG`, `P2 69.9/100`, `P3 V1 100/100`, `P4a` open target), accurate `"Server-verified behavioral score"` wording (also on relay HTML dashboard).
  - **Version sync & automated GitHub Release CI**: `Cargo.toml` workspace bumped `0.1.0 → 0.19.0` (`genofauna_core::version()`, `gf_version()`, relay & score all emit `0.19.0`), `publish-release` job added to `.github/workflows/release-etape16.yml`.
- [x] **All `v0.19.0` deployment & alignment actions completed (January 1, 2027)**: `git push origin main` + annotated tag `v0.19.0`, GitHub Release published (`Genofauna-Windows-x64.zip` + 3 OS workers), `genofauna.com` live (`4,407 IG`), `grid.genofauna.com` running `moteur: 0.19.0` (`profil: v2-pur`, server-verified **`record_ig: 4407`**), Unity `Planet 96` unified as single Tier 4 showcase with evolved [`genomes/omnivore-v2-19q.json`](../genomes/omnivore-v2-19q.json), and official proof report [`PREUVES-ETAPE-19-PALIER4.md`](PREUVES-ETAPE-19-PALIER4.md).
- [ ] *(Quick polish, ~5 min once Unity Editor is closed)*: rebuild `Genofauna-Windows-x64.zip` to include the streamlined `Planet 96` UI + `omnivore-v2-19q.json`, re-run `39/39` Unity EditMode tests, and refresh the `v0.19.0` GitHub Release asset (`--clobber`).

### 3. Active Priority — Track A (Citizen Compute Grid Autonomous Readiness & Step 20)
*TLS note: `grid.genofauna.com` certificate already verified valid (`NotAfter: 2027-03-25`).*
- [ ] **Citizen Grid Warm-Start (`contribuer` + relay)**: automatically seed fresh citizen parcels with verified V2 / Hall of Fame champions & inject Hall of Fame migrants when the remote queue is empty (ending cold-start `~500–600 IG` sessions).
- [ ] **10-Seed Server Parity**: align relay `/soumettre-record` verification seed count (`5 → 10`) with hardened local OOD scoring.
- [ ] **Terrestrial CTRNN Carnivores (`19s`)**: run `config/etape19s-carnivores-terrestres-v2.toml` to evolve genuine terrestrial CTRNN predators without 2-cable shark takeover.
- [ ] **Unlock `4,499 IG` Ceiling (`P4b`, `4,500–4,999 IG`)**: OOD benchmark for asymmetric roles / non-clone cooperation on heavy objects, followed by Substrate V2 freeze.
- [x] **`20a` (refactor)**: Split monolithic `monde.rs` (`13,911` LOC) bit-exact into **10 submodules** under `crates/genofauna-core/src/monde/` (`453/453` tests, `clippy -D warnings` clean, `empreintes_de_reference_de_l_etape_3` OK) + CTRNN `.gfrj` decoding fix (`rejeu.rs`).
- [ ] **`20a` (science — Tier 5, `5,000–5,999 IG`)**: 16-output/V2.1 cultural imitation + causal `palier5` (`≥ 5`-gen *cross-fostering* cultural ratchet).
- [ ] **`20b` (Tier 6)**: 3-band continuous vocal `playback` (compositional language & displaced reference).
- [ ] **`20c` (Tier 7)**: Portable composite `Liaison` (chained tool assembly & deferred planning).
- [ ] **`20d` *(optional)***: Multi-island batch GPU/SIMD HPC engine if needed for Tiers 6–8 (Theory of Mind, teaching, norms).
- [ ] **Step 21 (Track A horizon)**: Tier 9 Proto-Human Horizon, solo VR sanctuary, domestication.

### 4. Deferred — Track B (Living 3D Product & `Genofauna Runtime`, Step 22 — in its own time)
*Fed directly by the rich evolved lineages produced by Track A.*
- [ ] Playable 2–3 min vertical slice with interactive player avatar & full open-world V2 ecosystem.
- [ ] Designer authoring layer (*directed emergence*, zero scripted behavior: pressure maps, ecological sliders, drop-in pre-evolved lineages, production-oriented behavioral inspector).
- [ ] Production realtime runtime (strict `< 2 ms/frame` CPU budget via decoupled tick & graceful degradation, robust ecosystem save/load, determinism leveraged for multiplayer/replays, Unity package then Unreal plugin, dual commercial licensing + CLA).
