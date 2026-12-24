# Preuves de validation — Étape 15 (Socle « Grande Grille Citoyenne » & Échelle officielle `IG 0 → 10 000+`)

Date : 24 décembre 2026  
Spécification : [`docs/Etape-15.md`](Etape-15.md)  
Guide opérateur & contributeurs : [`docs/GUIDE-GRILLE-CITOYENNE.md`](GUIDE-GRILLE-CITOYENNE.md)  
Code : `crates/genofauna-lab/src/{score.rs,grille_securite.rs,grille.rs,contribuer.rs,main.rs}`, `scripts/empaqueter_worker.ps1`, `scripts/grille/{Caddyfile,deployer-relais-public-gcp.ps1}`.

---

## 1. Vérification logicielle et invariants

- `cargo fmt --all` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : **0 avertissement**.
- `cargo test --workspace` : **`370 / 370` tests Rust au vert** (`283` `genofauna-core` + `9` `genofauna-ffi` + `78` `genofauna-lab`), incluant **10 nouveaux tests dédiés Étape 15** :
  - `score::tests::{ig_respecte_verrou_palier1_et_anti_bloat, ig_monotone_sur_jalons_theoriques}` : zéro point pour le *bloat* neuronal (`5 000` câbles = `0 pt`), plafonnement strict à `999 IG` sans validation causale du Palier 1 ;
  - `grille_securite::tests::{jetons_inscription_verification_et_reputation, limiteur_debit_bloque_au_dela_du_plafond, parcelles_96_assignation_et_expiration, certificat_rejette_genome_fait_main_generation_zero}` ;
  - `grille::tests::{relais_public_securite_persistance_et_anti_triche, relais_rate_limiter_renvoie_429}` : vérifie `401` anonyme, `426` protocole obsolète v1, `400` rejet anti-triche (`generation == 0`), re-calcul serveur indépendant du score `IG`, persistance atomique après arrêt/redémarrage et `429` anti-spam ;
  - `contribuer::tests::{plage_horaire_jour_et_nuit_minuit, contribuer_inscription_parcelle_et_reprise_sur_relais_public}`.
- **Pureté du cœur & empreintes historiques** : **0 modification** dans `crates/genofauna-core` (zéro I/O, empreintes historiques `1–14` bit à bit intactes ; seule dépendance ajoutée : `ureq 3.6` + `rustls` pure Rust dans `genofauna-lab` pour le support client `https://` natif).
- **Conservation exacte de l'énergie (`Energie(i64)`)** : vérifiée à `100 %` sur tous les nœuds `contribuer` et `grille-noeud`.

---

## 2. Étalonnage historique officiel `genofauna-lab score` (`IG 0 → 10 000+`)

Protocole officiel (`target/validation-15d-score-final/`, `10` graines × `600 s` `fuite` + ablation causale plasticité en vie + `45 s` `playback` causal sur `config/etape14e-stereo.toml`) :

| Jalon historique | Empreinte | **Score officiel `IG`** | Palier atteint | Maîtrise / Pré-émerg. | Radar 6 axes *(Éco · Adapt · Comm · Soc · Outil · Cult)* | Mesures causales clés |
|---|---|---:|---|---|---|
| [`proies-5a.json`](../genomes/proies-5a.json) *(Étape 5a)* | `c25b4aad2bd81036` | **`357 IG`** | Palier 0 (`35,7 %`) | `237` + `120` | `76 · 17 · 0 · 0 · 0 · 0` | Survie `354,1 s` (`×3,86`), `CIC 0,000 b` |
| [`oiseau-10.json`](../genomes/oiseau-10.json) *(Étape 10c)* | `e666cc54b6964031` | **`503 IG`** | Palier 0 (`50,3 %`) | `383` + `120` | `100 · 50 · 0 · 0 · 0 · 0` | Survie `504,4 s` (`×5,50`), `CIC 0,000 b` |
| [`herbivore-terrestre-10.json`](../genomes/herbivore-terrestre-10.json) *(10c)* | `257fa15377e861b4` | **`647 IG`** | Palier 0 (`64,7 %`) | `380` + `267` | `100 · 49 · 39 · 0 · 0 · 8` | Survie `449,6 s` (`×4,90`), `CIC 0,069 b` |
| `grand-run-etape13b-100h` *(Étape 13b)* | `a8f60582e2611e3c` | **`673 IG`** | Palier 0 (`67,3 %`) | `302` + `371` | `100 · 18 · 66 · 7 · 0 · 31` | Survie `577,9 s` (`×6,13`), ablation plast. `+8,5 s`, `CIC 0,264 b`, `dir 0,000` |
| [`etalon-palier1.json`](../genomes/etalon-palier1.json) *(Boss fait main)* | `b89729e5d88f3001` | **`1 093 IG`** | Palier 1 (`9,3 %`) | `93` + `0` | `20 · 27 · 45 · 35 · 0 · 27` | Survie `91,8 s` (`×1,00`), `CIC 0,372 b`, `dir −0,055 / +0,100` |
| **[`champion-palier1-14e.json`](../genomes/champion-palier1-14e.json) *(14e GCP)*** | `6f7748cc182dbb67` | **`1 439 IG`** | **Palier 1 (`43,9 %`)** | **`439` + `0`** | **`99 · 83 · 85 · 100 · 0 · 96`** | **Survie `543,5 s` (`×5,92`, `0,0 %` tuées), ablation plast. `+29,3 s`, `CIC 1,041 b`, `diff 99,3 pts`, `dir B −0,155`, relais `0,653`** |

**Enseignements clés :**
- **Monotonie historique parfaite** : `357 → 503 → 647 → 673 → 1 093 (étalon) → 1 439 IG (champion 14e)` ;
- **Preuve causale directe de la plasticité en vie** : en gelant `DeltaNet/Hebb` par ablation contrôlée, la survie de `champion-palier1-14e.json` chute de `543,5 s → 514,2 s` (**`+29,3 s` de gain causal** prouvé !), et de `+8,5 s` sur `13b 100 h` ;
- **Verrou anti-triche validé** : `13b 100 h` malgré une survie record (`577,9 s`, `×6,13`) reste plafonné en Palier 0 (`673 IG`) faute de directionnalité bilatérale (`dir = 0,000`).

---

## 3. Test grandeur nature : Grande Grille Citoyenne (`15d`)

Protocole (`target/validation-15d-grille-final/`) :
- `1` relais public persistant (`grille-relais --public --etat-dir ... --ecoute 127.0.0.1:17981`) ;
- `3` workers `genofauna-lab contribuer` concurrents (`Alice`, `Bob`, `Chloe`, `--cpu 25`, `config/etape14e-stereo.toml`, `duree = 600 s`) ;
- **Arrêt brutal (`Stop-Process -Force`) et redémarrage du relais en plein vol à `t = 6 s`**.

| Vérification | Résultat mesuré | Statut |
|---|---|:---:|
| **Inscription auto + jetons persistés** | `3 / 3` workers (`Alice`, `Bob`, `Chloe`) reconnectés après redémarrage | ✅ |
| **Persistance atomique des parcelles `/96`** | **`3 / 96` parcelles actives** préservées malgré l'arrêt brutal | ✅ |
| **Échanges distribués & conservation énergie** | `21` échanges, `265` innovations Bedau, **`energie_exacte = true` sur `3 / 3` nœuds** (`pop 1 737 / 1 679 / 1 591`) | ✅ |
| **Re-vérification indépendante des records** | **`3 / 3` records** re-calculés côté serveur et inscrits au Hall of Fame (`Record IG = 327 IG` en 10 min simulées) | ✅ |
| **Protection anonyme & téléchargement génome** | `POST /parcelle` sans jeton → **`HTTP 401`** ; `GET /api/records/1/genome.json` → `200 OK` | ✅ |
| **Tableau de bord Web live & API JSON** | `GET /` (`13 336` car. HTML/CSS/SVG : grande jauge `IG`, radar 6 axes, grille 96 parcelles, Hall of Fame) + `GET /api/tableau-de-bord` (`200 OK`) | ✅ |

---

## 4. Empaquetage volontaire & Kit d'hébergement `0 €/mois`

- **Paquet autonome Windows 64-bit** : `scripts/empaqueter_worker.ps1` génère `target/dist/genofauna-worker-windows.zip` (**`2,76 Mo`**, incluant `genofauna-lab.exe` release avec HTTPS `rustls`, configs `14e`, génomes de référence, `Contribuer.bat` et `LISEZMOI.txt` — zéro Rust à installer).
- **Kit d'hébergement public `0 €/mois`** : [`scripts/grille/Caddyfile`](../scripts/grille/Caddyfile) + [`scripts/grille/deployer-relais-public-gcp.ps1`](../scripts/grille/deployer-relais-public-gcp.ps1) (GCP `e2-micro` Always Free `us-central1-a` + disque standard 10 Go + TLS Let's Encrypt automatique + service `systemd`), prêt à déployer sur demande explicite (aucune ressource cloud créée automatiquement).

**Conclusion Étape 15 :** **6 / 6 critères de [`docs/Etape-15.md`](Etape-15.md) validés**. Le socle collaboratif **Grande Grille Citoyenne** et l'**Indice Genofauna `IG (0 → 10 000+)`** sont opérationnels et prêts à alimenter directement la **Grande Refonte 3D (Étape 16)**.
