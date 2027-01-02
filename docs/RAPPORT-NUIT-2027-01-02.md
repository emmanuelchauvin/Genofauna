# Rapport de session de nuit — 2 janvier 2027

Session autonome complète (`2027-01-01 23:05` → `2027-01-02 05:05`), **zéro modification dans `crates/`** (`genofauna-core` intact, déterminisme et scores `IG` strictement préservés), **`0 €` résiduel GCP** (seule `genofauna-relais-public` `e2-micro` Always Free conservée).

---

## 1. Synthèse

| Volet | Résultat principal | Vérification |
|---|---|---|
| **TLS `grid.genofauna.com`** | Certificat **valide** (`NotAfter: 2027-03-25`, **`82,4 j`** restants), relais `v0.19.0 / v2-pur / record_ig_mondial: 4407` | L'alerte Python `urllib` du 01/01 venait de l'interception SSL locale Avast |
| **Unity `19bis-d` / `v0.19.1` (brouillon)** | **`50,8 FPS` moy / `52,2` méd** à `1600×900 Élevé` (**×6,6** vs `7,7 FPS` initiaux ; rendu pur `13,66 ms ≈ 73 FPS` + simu `6,02 ms`) | `56 / 56` EditMode · `453 / 453` Rust · `Genofauna-Windows-x64.zip` **`47,01 Mo`** |
| **GCP Wave 1 (`unif19s-20270102`, `72 h`)** | Record absolu complexité POET **`1 951,1`** (`+397,5`) + nouveau record **`archive-final` & `137` câbles : `4 399 IG`** | `4/4` nœuds `énergie exacte : OK`, `687` fichiers, VMs supprimées (`0 €`) |
| **GCP Wave 2 (`carnv2-20270102`, `48 h`, zéro requin)** | **`125` carnivores terrestres CTRNN profonds uniques** (vs `0` la veille) ; chasse **`46,0–49,0 %`** en `fuite` V2 | `4/4` nœuds `énergie exacte : OK`, `496` fichiers, VMs supprimées (`0 €`) |

---

## 2. Étape `19bis-d` & Release `v0.19.1` (brouillon GitHub)

- **Brouillon publié** : https://github.com/emmanuelchauvin/Genofauna/releases/tag/untagged-9a276004adf1ac015de7 (`Genofauna-Windows-x64.zip`, `47,01 Mo`, commit `9e84dbc` poussé sur `main`).
- **Optimisations URP / Flore / Faune** (look naturaliste préservé) :
  - `ReglagesGraphiques3D.cs` : `EchelleRenduUrp` adaptative HiDPI (plancher `0,68` en `Élevé` > 1080p), `MSAA 2×` et `shadowDistance = 140 m` en `Élevé` (`4×` / `280 m` en `Ultra`), `SSAO` réservé à `Ultra`.
  - `UniversalRP.asset` : shadow map `1024 px` et `SoftShadowQuality = 1` (3 cascades douces maintenues).
  - `RenduFloreInstanciee3D.cs` : ombres désactivées sur la végétation basse et au-delà de la distance d'ombre.
  - `AnimateurFaune3D.cs` : pool `LOD0` ramené à `20` rigs (`seuilLod0 = 72`) en `Élevé`, `14 / 60` en `Moyen`.
  - `PlaneteTempsReel3D.cs` : télémétrie CLI opt-in `-bench-fps`, `-bench-res`, `-bench-qualite`.
- **Benchmarks GPU réels (`Intel(R) Arc(TM) Graphics`, Planète 96, `986` créatures V2)** :
  - Avant (`2880×1659`, `Élevé`, `MSAA 4×`, `SSAO`, `2048 px`) : **`7,7 FPS`** (`p1 = 6,1`).
  - Après (`1600×900`, `Élevé`, `scale = 1,00`) : **`50,8 FPS` moy / `52,2` méd** (`p1 = 42,0`, `max = 56,4`, `frame_ms = 19,68`, `sim_ms = 6,02`).
  - Après (`1600×900`, `Moyen`, `scale = 0,90`) : **`48,3 FPS` moy / `49,1` méd** (`max = 70,0`).
  - Après (`2880×1659`, `Élevé`, `scale = 0,68`) : **`24,5 FPS` moy / `24,9` méd** (**×3,2**).
- Voir [PREUVES-ETAPE-19bis.md](PREUVES-ETAPE-19bis.md).

---

## 3. GCP Wave 1 — `unif19s-20270102` (`72 h` simulées, `~€0,98` Spot estimé)

- **Exécution** : `4/4` nœuds Grille à `72,00 h` (`10 178–11 312 s`, `énergie exacte : OK`, `+6 531 / -6 881` échanges Grille, `167 023` migrations locales).
- **POET `72/72`** (`2 436,59 s`, `MC 8/8`, `env admis 23`, `transferts 285/2`, `score max 0,757`) : **nouveau record absolu de complexité `comp max = 1 951,1`** *(précédent : `1 553,62` en `19k`)*.
- **Nouveau champion archivé** (validé `10/10` graines OOD durcies sur `config/etape19f-unification-p4.toml`) :
  - [champion-palier4-compact-20270102.json](file:///c:/Devs/Genofauna/genomes/champion-palier4-compact-20270102.json) (`eu4-p23-1/polaire/archive-final.json`, sha1 `2eebf0073af9`, empreinte `e0d2ebd265810c93`) :
    - **`4 399 IG`** (**Palier 4 `4/4`**, **nouveau record `archive-final`** `+3 IG` vs `4 396 IG` et **nouveau record `137` câbles** `+11 IG` vs `4 388 IG`).
    - `137` câbles actifs / `24` neurones cachés · survie `212,0 s` (`×2,27`, `1,5 %` tuées).
    - `P1b ✓` (`ém 100 %`, `CIC 0,877 b`, `diff 61,5 pts`, `relais 0,769`) · `P2 ✓ 0,66` (`Δd +1,89 u`) · `P3 V2.3 ✓ 0,86` (`cass. 80 %`) · `P4a ✓ 0,82` (`duo 100 %`).
    - Radar : `Éco 78 % · Adapt 76 % · Comm 95 % · Soc 96 % · Outil 96 % · Cult 97 %`.

---

## 4. GCP Wave 2 — `carnv2-20270102` (`48 h` simulées, zéro requin, `~€0,65` Spot estimé)

- **Exécution** (`config/etape19s-carnivores-terrestres-v2.toml`) : `4/4` nœuds Grille à `48,00 h` (`8 092–8 198 s`, `énergie exacte : OK`, `+4 492 / -4 604` échanges Grille, `114 821` migrations locales).
- **POET `48/48`** (`1 645,54 s`, `MC 8/8`, `env admis 15`, `transferts 192/0`, `score max 0,723`, `comp max 611,6`, `énergie exacte : OK`).
- **Percée bestiaire** : sur `126` carnivores uniques (`regime ≥ 0,65` + mâchoire), **`125` sont des carnivores terrestres CTRNN profonds** (`41–120` câbles, `16–19` cachés, `aq < 0,5`, `vol < 0,5`, `105` avec `r ≥ 1,25` et vision proie `canal = 1`).
- **2 champions archivés & validés en `fuite` V2 (`10` graines vs `proies-5a.json`) et *smoke test* coexistence `600 s` (`énergie exacte : OK`)** :
  - [carnivore-terrestre-v2-20270102.json](file:///c:/Devs/Genofauna/genomes/carnivore-terrestre-v2-20270102.json) (`archive-final`, `desc = 33`, sha1 `30aad5a2aae3`) : `r = 1,34`, `37` câbles / `17` cachés, `c1 = 7`, `regime = 1,00`, `aq = 0,03`, `vol = 0,07`, `machoire = 0,88` → **`46,0 %` de proies tuées (`92/200`)**, durée de vie des proies `435,1 s` (`7,5 %` vivantes).
  - [carnivore-poet-v2-20270102.json](file:///c:/Devs/Genofauna/genomes/carnivore-poet-v2-20270102.json) (`POET foret_v5`, sha1 `40b8ac2eec36`) : `r = 1,28`, `43` câbles / `19` cachés, `c1 = 8`, `regime = 1,00`, `aq = 0,30`, `vol = 0,07`, `machoire = 0,88` → **`49,0 %` de proies tuées (`98/200`)**, durée de vie des proies `344,7 s` (`1,0 %` vivantes).

---

## 5. Nettoyage GCP (`0 €` résiduel confirmé)

Toutes les VMs temporaires des deux vagues (`genofauna-worker-eu1`, `genofauna-worker-eu4`, `genofauna-worker-poet`, `genofauna-relais`) ont été supprimées après vérification de la synchronisation GCS. Seule **`genofauna-relais-public`** (`us-central1-a`, `e2-micro` Always Free, `35.206.124.154`) reste active.

## 6. Prochaines étapes conseillées

1. Valider visuellement et publier la Release **`v0.19.1`** (actuellement en brouillon GitHub) après un essai rapide de `Genofauna.exe`.
2. Intégrer `carnivore-terrestre-v2-20270102.json` et `champion-palier4-compact-20270102.json` dans la vitrine `Planète 96` (ou tester les allures `19bis-c` de ces prédateurs).
3. Ouvrir **`20a` (Palier 5 — cliquet culturel / *cross-fostering*)** sur branche dédiée.
