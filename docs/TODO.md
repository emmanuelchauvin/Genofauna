# Genofauna — Active TODO List

*Last updated: December 29, 2026 (**Cumulative Tier 3 `3,396 IG` (`P1+P2+P3`)** + **Logo integrated** on Web & Unity, pushed `037c25c` & `afbe634`, **`~9,224` total island-hours**, `unif19f` ready for tonight)*

---

## Completed Milestones (Steps 16 → 19e)
- ✅ **Website live at [https://genofauna.com](https://genofauna.com)** (`0 €/mo`, Cloudflare Workers Static Assets, English default + FR toggle, Light/Dark, vertical 10-Tier `IG` Thermometer updated in repo to **`3,396 IG` / `33.96%`**, Genofauna logo integrated in navbar/hero/footer/favicon/OG, interactive 3D Gallery, 1-click downloads).
- ✅ **Public Citizen Compute Grid Relay live at [https://grid.genofauna.com](https://grid.genofauna.com)** (`0 €/mo`, GCP Always Free `e2-micro` `35.206.124.154`, Caddy HTTPS, CORS enabled). *(All temporary Spot worker VMs deleted → `0 €` residual.)*
- ✅ **GitHub Release `v0.18.0` published** ([emmanuelchauvin/Genofauna](https://github.com/emmanuelchauvin/Genofauna), `AGPLNC-1.0`, `GfObjetPhysique` FFI, 3D V2.3 rendering, `◆ P3/P4 V2` showcase, bundled worker V2).
- ✅ **Step 17 (SIMD AVX2 + Tiers 2 & 3 infra + OOD) — [`PREUVES-ETAPE-17.md`](PREUVES-ETAPE-17.md)**:
  - `17a` AVX2/SSE2 SoA granule filtering + flat spatial grids (`×1.47` bit-exact).
  - **Badge P3 Simple Tools OOD `100.0/100`** (`10/10` OOD seeds, `0.0 u` ablation) on [`genomes/champion-outils-palier3-18ab.json`](../genomes/champion-outils-palier3-18ab.json).
- ✅ **Step 18 (Evolutionary Substrate V2 + Tier 4) — [`PREUVES-ETAPE-18.md`](PREUVES-ETAPE-18.md)**:
  - `18a` V2.1 ABCD meta-plasticity + eligibility traces + internal neuromodulators.
  - `18b` V2.2 *Fast Weights* + individual signatures.
  - `18c` V2.3 unified `ObjetPhysique` + `palier4` dual ablation → **Badge P4 Heavy-Object Cooperation OOD `82.9/100`** (`100%` duo / `0%` solo / `0%` frozen) on [`genomes/champion-coop-palier4-18v2.json`](../genomes/champion-coop-palier4-18v2.json) (+ confirmation `82.1/100`).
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

- ✅ **Genofauna Logo & Branding (`afbe634`)**: transparent logo (`logo-genofauna.png`, `logo-icon.png`, `logo-og.jpg`) integrated into Web (`index.html`, `styles.css`) and Unity (`LogoGenofauna.png`, `IconeGenofauna.png` in `InterfaceModerne3D.cs` & `BuildGenofauna.cs`). Verified: **`39/39` Unity 6.7 EditMode** + **`428/428` Rust tests** (`clippy -D warnings` clean).

---

## Next Up (Start Here in New Session)

### 1. Tonight — Launch Overnight GCP Spot Run **`unif19f` (`P1+P2+P3+P4` → `4,000–4,999 IG`)**
- [x] **Created & smoke-tested `config/etape19f-unification-p4.toml`** + **`POP_MODE=unif19f`** (`seuil_speciation = 2.2`, `seuil_elagage_bloat = 230`, `aride` P4 turbo `56` heavy × `320 u`, `polaire` P3+P4; `1,800 s` smoke-test `4258c94d9f3eac1e`, exact energy OK, `34.2%` `[1234]` in `polaire` at `30 min`).
- [x] **Updated Web (`genofauna.com`), Roadmaps (`ROADMAP.md`, `ROADMAP.fr.md`, `README.md`) & Unity** to **`3,396 IG` (Cumulative Tier 3 / `33.96%` thermometer, `9,224.4` island-h, `1,387,840` Bedau)** (`037c25c`).
- [ ] **Launch tonight (planned ~`7 h 30 – 8 h 00` real time, `~€1.60–2.00` Spot, `~1 h 05` for POET `75` iters):**
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts\gcp\deployer-grille-gcp.ps1 -ProjectId genofauna -RunTag unif19f-20261229 -DureeHeures 75 -ConfigEquilibre config/etape19f-unification-p4.toml -ConfigPression config/etape19f-unification-p4.toml -PopMode unif19f
  ```
  - Pull results (`target/gcp-run-unif19f-20261229`), delete temp VMs while keeping `genofauna-relais-public` (`0 €` residual), scan checkpoints + finals for `4,000+ IG` (`P1+P2+P3+P4`), verify on `10/10` OOD seeds.

### 2. Quick Checks & Packaging
- [ ] **Verify live deploy of `genofauna.com`**: confirm Cloudflare Workers auto-deployed the **`3,396 IG` / `33.96%` thermometer** update (`9,224.4 h`, `1,387,840` Bedau); otherwise run `npx wrangler login` + `npx wrangler deploy`.
- [ ] **Refresh Unity build / GitHub Release** *(optional, after 19f or for `3,396 IG`)*: rebuild `Genofauna-Windows-x64.zip` so the standalone client reflects the updated `3,396 IG` defaults (`ClientGrille3D.cs`, `JaugeIgEtRadarVE.cs`, `InterfaceModerne3D.cs`).
- [ ] **Clean up / review 4 pre-existing unrelated modified files** left untouched in git: `crates/genofauna-ffi/include/genofauna.h`, `scripts/empaqueter_worker.ps1`, `scripts/gcp/arreter-grille-gcp.ps1`, `unity/GenofaunaViewer/ProjectSettings/ProjectSettings.asset`.

### 3. Deeper Horizon (Step 19+ / 20)
- [ ] **GPU acceleration (`wgpu`)** for `×5–×30` throughput on compatible GPUs.
- [ ] **Tier 4 asymmetric roles** (differentiated specialist roles in duo/pack cooperation).
- [ ] **Tier 5 (`5,000 – 5,999 IG` — Cumulative Culture)**: cross-fostering causal ratchet test (`≥ 5` generations).
- [ ] **Community & Scaling**: Discord + record webhooks, contributor accounts/badges, multi-globe scaling beyond 80% Planet 96 capacity.
