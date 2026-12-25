# Guide — The Citizen Compute Grid (*Genofauna@Home*)

*[Version française : GUIDE-GRILLE-CITOYENNE.md](GUIDE-GRILLE-CITOYENNE.md)*

This guide explains how to **contribute idle compute** toward climbing the 10 Cognitive Tiers (`IG 0 → 10,000+`, up to the **Proto-Human Horizon**) and how to **host a public HTTPS relay at `€0/month`**.

---

## 1. Contribute from Any PC (1 Command)

### Option A — Standalone Windows Worker Pack (zero Rust required)
1. Build (or download) the lightweight pack:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\empaqueter_worker.ps1
   ```
   This generates `target\dist\genofauna-worker-windows.zip` (~3–5 MB).
2. Unzip and double-click **`Contribuer.bat`**:
   - Enter the relay URL (`https://grille.genofauna.com`), your public handle, and your CPU budget (`50%` default).
   - Optional: set an overnight schedule (e.g. `23:00-07:00`) so it only computes while you sleep.

### Option B — Command Line (`genofauna-lab`)
```bash
genofauna-lab contribuer \
  --relais https://grille.genofauna.com \
  --pseudo YourName \
  --cpu 50 \
  --horaires 23:00-07:00 \
  --dossier worker-data \
  --sessions 24 \
  --duree 3600
```

**What `contribuer` handles automatically:**
1. Registers once with the relay (`POST /inscrire`) and saves its token in `worker-data/identite.json`.
2. Claims a free **planetary parcel out of 96** (`POST /parcelle`).
3. Strictly honors your `--cpu` cap (dedicated `rayon` thread pool) and `--horaires` schedule (auto-sleeps outside your window).
4. Resumes automatically from the latest checkpoint after a reboot.
5. Exchanges migrating species under **exact energy conservation (`Energie(i64)`)**.
6. Submits top evolved lineages (`generation ≥ 5`) at session end for **independent server-side `IG` verification** into the Hall of Fame.

---

## 2. Measure the Official `IG (0 → 10,000+)` Score

```bash
# Single genome
genofauna-lab score --genome genomes/champion-palier1-14e.json

# Full archipelago run directory
genofauna-lab score --config config/etape14e-stereo.toml --dossier target/my-run --sortie ig-report.json
```

---

## 3. Host a Secure Public Relay at `€0/month` (GCP Always Free + Caddy HTTPS)

A relay does not run continuous evolution: it manages migration queues, the 96 planetary parcels, atomic persistence, the live web dashboard (`GET /`), and on-demand record verification. A single **GCP Always Free `e2-micro` VM** (`us-central1-a`, `20 GB` standard disk, `STANDARD` network tier) is sufficient at **`€0/month`**.

### Local / LAN Quick Test
```bash
genofauna-lab grille-relais --ecoute 0.0.0.0:7878 --public --etat-dir target/relais-etat
```
Open **`http://127.0.0.1:7878/`** in your browser to view the live **IG Gauge**, **6-axis SVG radar**, **96-parcel map**, and **Verified Hall of Fame**.

### GCP Always Free (`€0/month`) with Automatic HTTPS
1. Run the deployment script:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts\grille\deployer-relais-public-gcp.ps1 `
     -ProjectId genofauna -Domaine grille.genofauna.com
   ```
2. Point a DNS `A` record (`grille.genofauna.com` → VM external IP, Proxy OFF / grey cloud in Cloudflare) so Caddy automatically provisions the Let's Encrypt TLS certificate.

---

## 4. Built-In Security & Anti-Cheat (Protocol v2)

| Safeguard | Relay Behavior (`grille-relais --public`) |
|---|---|
| **Protocol version** | Rejects outdated clients (`version != 2`) with **`426 Upgrade Required`**. |
| **Authentication** | Rejects unauthenticated requests with **`401 Unauthorized`** (tokens stored only as salted hashes). |
| **Rate limiting** | Sliding-window throttling (`--max-req-par-min`), returns **`429 Too Many Requests`**. |
| **Anti-bloat & quarantine** | Returns **`400`** for invalid genomes or `> 1,024` cables / `> 128` hidden neurons; progressive migrant throughput by node reputation (`2 → 8 → 32`). |
| **Hall of Fame anti-cheat** | Rejects hand-crafted genomes (`generation < 5`) + **independently recomputes the deterministic `IG` score server-side** (client-reported scores are never trusted). |
| **Atomic persistence** | Crash-safe `.tmp → rename` writes in `--etat-dir` (`etat-relais.json`, `parcelles-96.json`, `hall-of-fame.json`, `jetons.json`, `records/`). |
