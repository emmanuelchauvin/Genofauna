# Genofauna — Active TODO List

*Last updated: December 25, 2026 (post-Step 16 public launch — `genofauna.com`, `grid.genofauna.com`, and GitHub `v0.16.0` all LIVE)*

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
- [ ] **Interactive `Join Grid` onboarding modal (30s guided flow)**:
  - Let visitors enter their handle, CPU cap (`25% / 50% / 75%`), and optional overnight schedule (`23:00-07:00`) to generate a personalized copy-paste command + 1-click links to `Genofauna-Windows-x64.zip`, `genofauna-worker-windows.zip`, and `grid.genofauna.com`.
- [ ] **Contributor Accounts & Retention Loops** *(later)*:
  - Reserved public handle (GitHub/Discord/Google OAuth), persistent discoverer badges (*Tier 1 Pioneer*, *First Tier 2 Discoverer*, *100h Evolved*), live lineage tracker across other players' parcels, and shareable 3D Champion Showcase cards.
- [ ] **Discord Community & Webhook** *(deferred)*:
  - Create official Discord server, link it on `genofauna.com` / `README.md`, and wire automatic relay webhook alerts when a new world `IG` record or Cognitive Tier is unlocked.

### 2. Multi-Player & Planetary Scaling Decisions
- [ ] **Test live end-to-end contribution** on `https://grid.genofauna.com` using both `Genofauna.exe` (integrated worker) and `Contribuer.bat` (`genofauna-worker-windows.zip`) and watch parcel #1 light up live on `genofauna.com`.
- [ ] **Planetary capacity & Multi-Globe design**: define parcel allocation policy (1 vs. 4 parcels/player on Planet 96, auto-spawning Globe #2 when >80% full, spectator mode for central/featured worlds).

### 3. Step 17 — Race to Tiers 2 → 4 & SIMD/GPU Acceleration (`docs/ROADMAP.md`)
- [ ] **SIMD / Hot-Kernel Optimization**: accelerate spatial perception & CTRNN evaluation (`×5–×30` throughput per volunteer PC) while preserving strict determinism (`ChaCha8Rng`) and exact `Energie(i64)`.
- [ ] **Tier 2 (`2,000 – 2,999 IG` — Social Memory & Individual Recognition)**: neutral short-range identity signals, social reputation memory, and causal `genofauna-lab palier2` benchmark.
- [ ] **Tier 3 (`3,000 – 3,999 IG` — Simple Tool Use)** & **Tier 4 (`4,000 – 4,999 IG` — Role Cooperation)**: neutral manipulable objects and causal role-ablation benchmarks.
