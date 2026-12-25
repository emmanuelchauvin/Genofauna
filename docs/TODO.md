# Genofauna — Active TODO List

*Last updated: December 26, 2026 (v0.16.0 Windows/Worker ZIPs updated on GitHub, Step 17a SIMD/SoA & Step 17b Tier 2 Social Memory shipped, overnight 160h Palier 2 run launched)*

---

## Completed Today (Step 16 & Public Launch)
- ✅ **Website live at [https://genofauna.com](https://genofauna.com)** (`0 €/mo`, Cloudflare Workers Static Assets, English default + FR toggle, Light/Dark mode, vertical 10-Tier `IG` Thermometer, interactive 3D Gallery, 1-click Release downloads).
- ✅ **Public Citizen Compute Grid Relay live at [https://grid.genofauna.com](https://grid.genofauna.com)** (`0 €/mo`, GCP Always Free `e2-micro` `35.206.124.154`, Caddy automatic Let's Encrypt HTTPS, bilingual EN/FR dashboard, CORS enabled, Tier 1 champion verified server-side at `1,345 IG`).
- ✅ **GitHub repository public & Release `v0.16.0` published** ([emmanuelchauvin/Genofauna](https://github.com/emmanuelchauvin/Genofauna)):
  - License **`AGPLNC-1.0`** (`LICENSE`: Network Copyleft + NO CLAUDE exclusion + trademark protection)
  - `README.md`, `docs/ROADMAP.md`, `docs/CITIZEN-GRID-GUIDE.md` in English by default (`docs/ROADMAP.fr.md` archived)
  - `Genofauna-Windows-x64.zip` (`43.92 MB`) & `genofauna-worker-windows.zip` (`2.76 MB`) verified public `HTTP 200 OK`
- ✅ **Standalone 3D Client (`Genofauna.exe`) upgraded**:
  - `ScaleWithScreenSize (1680×945)` + enlarged welcome menu + Dynamic 2048×2048 multi-atlas `Inter` SDF font (Unity 6.7 Advanced Text Generator compatible)
  - Bilingual EN/FR (English default) + Settings modal z-order fixed + `◆ 3D View` turntable showcase + default relay `https://grid.genofauna.com`
  - **373/373 Rust tests** + **39/39 Unity EditMode tests** passing.

---

## Next Up (Backlog for Next Session)

### 1. Website & Community Polish (`genofauna.com`)
- [x] **Interactive `Join Grid` onboarding modal (30s guided flow)** (`web/index.html`, `web/styles.css`, `web/app.js`):
  - Two clear paths (*3D Client + Grid* vs. *Background Worker*), handle + CPU cap (`25% / 50% / 75%`) + overnight schedule (`23:00-07:00`) + OS selector (`Windows` / `Linux & Mac`), instant copy-paste command, bilingual EN/FR, Light/Dark, direct map & `grid.genofauna.com` links.
- [x] **Deploy updated `web/` to Cloudflare (`genofauna.com`) & rebuild `Genofauna-Windows-x64.zip` release** (`43.94 MB` + `genofauna-worker-windows.zip` `2.77 MB` live on GitHub `v0.16.0`, `39/39` Unity EditMode tests passing).
- [ ] **Contributor Accounts & Retention Loops** *(later)*:
  - Reserved public handle (GitHub/Discord/Google OAuth), persistent discoverer badges (*Tier 1 Pioneer*, *First Tier 2 Discoverer*, *100h Evolved*), live lineage tracker across other players' parcels, and shareable 3D Champion Showcase cards.
- [ ] **Discord Community & Webhook** *(deferred)*:
  - Create official Discord server, link it on `genofauna.com` / `README.md`, and wire automatic relay webhook alerts when a new world `IG` record or Cognitive Tier is unlocked.

### 2. Multi-Player & Planetary Scaling Decisions
- [x] **Test live end-to-end contribution** on `https://grid.genofauna.com` (`genofauna-lab contribuer` → parcel #1/96 `savane` lit up live with exact `Energie(i64)`).
- [x] **Light Unity ↔ Grid unification (Compromise)**:
  - Simplified Unity UI (`InterfaceModerne3D.cs`) to **2 clear modes**: `Planet 96 (Citizen Grid)` + `★ Tier 1 Showcase` (removed redundant `Globe 6` and `Continent 2×2` buttons).
  - Added **« Watch My Grid Parcel in 3D »** (`ClientGrille3D.cs` + `PlaneteTempsReel3D.cs`), loading the real worker population (`worker-grille/simulation`) with `etape14e-stereo.toml` directly into `Planet 96` (worker sessions shortened to `300 s` simulated so a first 3D snapshot is ready in ~20 s).
- [ ] **Planetary capacity & Multi-Globe design** *(when active player base grows)*: neighbor-routed migrations on Planet 96, spectator snapshots, auto-spawning Globe #2 above 80% capacity.

### 3. Step 17 — Race to Tiers 2 → 4 & SIMD/GPU Acceleration (`docs/ROADMAP.md`, `docs/Etape-17.md`)
- [x] **17a — SIMD / Hot-Kernel Optimization**: `GrilleGranulesSoA` + AVX2/SSE2 bit-exact filtering (`perception.rs`), `GrillePlate` for stereo signals & acoustic cries (`culture.rs`, `monde.rs`), zero-clear CTRNN buffer (`cerveau.rs`) — **`−32 %` (`×1.47`)** measured on dense world (`923` creatures, `4,167` granules) with strict bit-for-bit determinism.
- [x] **17b — Tier 2 (`2,000 – 2,999 IG` — Social Memory & Individual Recognition)**: `memoire_sociale.rs` (opt-in `[memoire_sociale]`, fixed-size associative table, `ReputationProche` & `FamiliariteProche` inputs, `Genome::memoire_sociale`), causal `genofauna-lab palier2` anti-cheat benchmark with ablation, `IG 2,000 – 2,999` tier unlock in `genofauna-lab score`, `config/etape17b-palier2-social.toml`, and **160h overnight evolutionary run** (`scripts/lancer-grand-run-nuit-17b.ps1`).
- [ ] **17b (next morning)**: analyze overnight run `target/grand-run-nuit-17b-20261226/score-ig-final.json` & iterate toward first 100% evolved Tier 2 champion (`≥ 2,000 IG`).
- [ ] **17c/17d — Tier 3 (`3,000 – 3,999 IG` — Simple Tool Use)** & **Tier 4 (`4,000 – 4,999 IG` — Role Cooperation)**: neutral manipulable objects and causal role-ablation benchmarks.
