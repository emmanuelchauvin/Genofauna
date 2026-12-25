# Genofauna

**Open-Ended Evolutionary Intelligence, Living 3D Planet & Citizen Compute Grid (*Genofauna@Home*).**

🌐 **Live Portal & Cognitive Thermometer:** [genofauna.com](https://genofauna.com)  
🗺️ **Roadmap & 10-Tier Cognitive Scale (`IG 0 → 10,000+`):** [docs/ROADMAP.md](docs/ROADMAP.md) ([Version française](docs/ROADMAP.fr.md))  
🤝 **Citizen Compute Grid Guide:** [docs/CITIZEN-GRID-GUIDE.md](docs/CITIZEN-GRID-GUIDE.md) ([Guide français](docs/GUIDE-GRILLE-CITOYENNE.md))

---

![Genofauna 3D — Tier 1 Stereo Champions & Live IG Grid](web/images/palier1-stereo.jpg)

## What is Genofauna?

Genofauna is an artificial life and open-ended evolutionary intelligence engine built on three non-negotiable scientific principles:

1. **Zero scripted behaviors:** bodies, sensory layouts, recurrent continuous-time neural networks (**CTRNN** with evolvable time constants $\tau_i$), **DeltaNet** / **Hebbian** lifetime synaptic plasticity, thermal nests, food caches, and multi-channel stereo communication all emerge strictly through natural selection.
2. **Exact energy conservation (`Energie(i64)`):** not a single millesimal of energy is created or lost — including across inter-biome migrations, food caching, parental care, living soil decomposition, endozoochory (seed dispersal), and distributed Grid exchanges.
3. **Bit-for-bit determinism (`ChaCha8Rng`):** every simulation and every Hall of Fame score is strictly reproducible across sequential and parallel (`rayon`) execution, enabling deterministic server-side anti-cheat verification.

---

## Verified Milestone: Tier 1 Reached via 100% Pure Evolution (`1,439 IG`)

Genofauna tracks intelligence on an objective, logarithmic **10-Tier Cognitive Scale (`IG 0 → 10,000+`)** where zero points are awarded for neural bloat — only reproducible causal behavioral tests count:

| Tier | `IG` Range | Unique Causal Cognitive Lock | Archetype | Status |
|---:|---:|---|---|---|
| **0** | `0 – 999` | Ecological survival, CTRNN memory, DeltaNet/Hebb learning, nests | Insect / Fish | ✅ Reached |
| **1** | `1,000 – 1,999` | **Causal multi-channel communication** (`CIC ≥ 0.30 b`, `SigA ≠ SigB`, stereo hearing) | Social Bird | ✅ **Reached (`1,439 IG`)** |
| **2** | `2,000 – 2,999` | **Social memory & individual recognition** (ally vs. cheater reputation) | Social Rodent / Corvid | 🎯 Next Target |
| **3** | `3,000 – 3,999` | **Simple object manipulation & tool use** | Otter / Octopus | 🔭 Planned |
| **4** | `4,000 – 4,999` | **Role-differentiated cooperation** (proven by causal ablation) | Wolf / Orca | 🔭 Planned |
| **5–8** | `5,000 – 8,999` | Cumulative culture → Compositional language → Chained tools → Theory of Mind | Cetacean → Late Hominid | 🔭 Citizen Grid |
| **9** | `9,000 – 10,000+` | **★ Proto-Human Horizon** (division of labor, exchange, cumulative symbolic culture) | **North Star** | ★ Ultimate Horizon |

The reigning champion [`genomes/champion-palier1-14e.json`](genomes/champion-palier1-14e.json) evolved during a **640.7 simulated-hour** distributed POET/PBT run (24 vCPUs, 11,760 migrations, 622,257 Bedau innovations, exact energy conservation 5/5) and achieves:
- **Official Score:** **`1,439 IG`** (Tier 1 — Causal Communication)
- **Causal Information Content (`CIC`):** **`1.006 bit`** (vs. `0.000 bit` non-communicative baseline)
- **Causal A/B Differentiation:** **`98.8 pts`** between `SigA` and `SigB`
- **Survival Ratio:** **`×5.92`** against the hand-crafted benchmark

| Polar & Savanna Biomes (3D PBR + MODES) | Aquatic Ecosystem, Top 10 & Nests |
| :---: | :---: |
| ![Polar & Savanna Biomes](web/images/polaire-3d.jpg) | ![Aquatic Ecosystem](web/images/ecosysteme-lac.jpg) |

---

## Architecture

| Path | Role |
|---|---|
| `crates/genofauna-core` | Pure Rust simulation core (zero I/O, zero network): genome, CTRNN, DeltaNet/Hebb plasticity, ecology, co-evolving living soil & flora, niche construction, stereo communication, archipelagos & migrations. |
| `crates/genofauna-lab` | High-throughput CLI laboratory (`rayon`): evolution runs, POET/PBT meta-evolution, causal playback tests, inter-epoch tournaments, official `IG` scoring, distributed Citizen Grid relay (`grille-relais`) & lightweight worker (`contribuer`). |
| `crates/genofauna-ffi` | C ABI bridge (`include/genofauna.h`) exposing the Rust core to Unity as a native shared library (`genofauna_ffi.dll` / `.so` / `.dylib`). |
| `unity/GenofaunaViewer` | **Unity 6.7 LTS (`6000.7.0f1`)** real-time 3D planet client (Cubed Sphere 6-face Globe, 96-parcel Planet, 100% UI Toolkit HUD, zoomable `Painter2D` CTRNN brain inspector, 3D turntable Champion Showcase, live Grid & 1-click Hall of Fame injection). |
| `web/` | Static community portal deployed at [genofauna.com](https://genofauna.com) (Cloudflare Workers Static Assets) with vertical IG thermometer, 3D preview gallery, 96-parcel map, Hall of Fame, FR/EN & Light/Dark toggles. |
| `config/` & `genomes/` | TOML ecosystem configurations and verified evolved champion genomes (JSON). |
| `scripts/` | Build, packaging, Windows installer, Linux/macOS builds, and `€0/mo` GCP Always Free relay deployment scripts. |

---

## Quick Start

### 0. 1-Click Downloads (Windows 64-bit)
- **Full 3D Client (`Genofauna.exe` + bundled Grid worker, 44 MB):** [Download `Genofauna-Windows-x64.zip`](https://github.com/emmanuelchauvin/Genofauna/releases/latest/download/Genofauna-Windows-x64.zip)
- **Lightweight Citizen Grid Worker (`Contribuer.bat`, ~3 MB, no GPU needed):** [Download `genofauna-worker-windows.zip`](https://github.com/emmanuelchauvin/Genofauna/releases/latest/download/genofauna-worker-windows.zip)

### 1. Prerequisites (Build from Source)
- **Rust:** pinned automatically via `rust-toolchain.toml` (`rustup`).
- **Windows:** Visual Studio C++ Build Tools (*Desktop development with C++*).
- **Unity 6.7 LTS (`6000.7.0f1`)** *(optional — only needed to build or edit the 3D client)*.

### 2. Build & Verify the Rust Workspace
```bash
cargo build --release
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

### 3. Score a Champion Genome (`IG 0 → 10,000+`)
```bash
cargo run -p genofauna-lab --release -- score --genome genomes/champion-palier1-14e.json
```

### 4. Contribute to the Citizen Compute Grid (*Genofauna@Home*)
No GPU or Unity install required — lend idle CPU overnight with strict CPU cap and schedule:
```bash
genofauna-lab contribuer \
  --relais https://grid.genofauna.com \
  --pseudo YourName \
  --cpu 50 \
  --horaires 23:00-07:00
```
See [docs/CITIZEN-GRID-GUIDE.md](docs/CITIZEN-GRID-GUIDE.md) for 1-click Windows worker packaging and `€0/mo` public relay hosting.

### 5. Build the Standalone 3D Client
- **Windows 64-bit (`Genofauna.exe` + bundled `genofauna-lab.exe` + ZIP):**
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts/build_windows.ps1
  ```
- **Linux / macOS:**
  ```bash
  ./scripts/build_linux.sh
  ./scripts/build_macos.sh
  ```
- **Unity Editor (native plugin refresh):**
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts/build-unity-plugin.ps1
  ```
  Then open `unity/GenofaunaViewer` in Unity 6.7 LTS and press **Play** on `Assets/Scenes/Planete3D.unity`.

---

## Key `genofauna-lab` CLI Commands

| Command | Purpose |
|---|---|
| `genofauna-lab score` | Computes the official deterministic **`IG (0 → 10,000+)`** cognitive score & 6-axis radar for a genome or archipelago run. |
| `genofauna-lab contribuer` | 1-command Citizen Grid worker (`--relais`, `--pseudo`, `--cpu`, `--horaires`, automatic checkpoint resume & Hall of Fame submission). |
| `genofauna-lab grille-relais` | Launches the persistent HTTP/JSON Grid relay v2 (`--public --etat-dir`), web dashboard (`GET /`), 96-parcel allocator, and server-side anti-cheat verifier. |
| `genofauna-lab evoluer` | Runs `N` deterministic parallel evolutionary replicas (`--config`, `--duree`, `--repliques`, `--sortie`). |
| `genofauna-lab meta` | Runs Population-Based Training (PBT) / POET open-ended co-evolution across biomes. |
| `genofauna-lab playback` | Runs causal acoustic/signal playback experiments measuring `CIC` (Causal Information Content) and `SigA/SigB` differentiation. |
| `genofauna-lab tournoi` | Runs inter-epoch evolutionary arms-race tournaments (`t_end` vs. `t_start`). |
| `genofauna-lab determinisme` | Verifies bit-for-bit determinism across two independent runs. |

---

## Documentation & Scientific Proofs

- [docs/ROADMAP.md](docs/ROADMAP.md) — Strategic vision, 10-Tier `IG` scale, compute estimates, and detailed roadmap (Steps 1–19)
- [docs/CITIZEN-GRID-GUIDE.md](docs/CITIZEN-GRID-GUIDE.md) — Running a worker, scoring genomes, hosting a `€0/mo` HTTPS relay, and anti-cheat architecture
- `docs/PREUVES-ETAPE-1.md` … `docs/PREUVES-ETAPE-16.md` — Empirical validation reports, ablation studies, and proof logs for every completed step *(historical lab notebooks written in French)*
- `docs/DECISIONS.md` — Architectural & scientific decision log

---

## License

Licensed under the **Genofauna Network Copyleft + NO CLAUDE License (`AGPLNC-1.0`)** — see [LICENSE](LICENSE).
- Free to study, modify, and redistribute under strong network copyleft (modified forks and hosted Grid relays must remain open under the same license).
- Includes the **NO CLAUDE exclusion** (`MITNC-1.0` Section 2 / EU Directive 2019/790 Art. 4(3) TDM opt-out).

