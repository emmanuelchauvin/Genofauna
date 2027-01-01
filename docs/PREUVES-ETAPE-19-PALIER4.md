# Preuves — Étape 19 : Clôture Palier 4 (`4/4` Quadruple-Badge `4 407 IG`), Substrat V2 Pur & Grille V2 (`v0.19.0`)

**Date de clôture :** 1er janvier 2027  
**Statut :** **✅ Étape 19 officiellement close** — Palier 4a (`4/4` : `P1b + P2 + P3 V2.3 + P4a`) conquis et stabilisé en `archive-final` sur **Substrat V2 Pur** (zéro module V1, zéro comportement scripté), validé sur **`10/10` graines OOD durcies**, **`v0.19.0`** publiée en ligne (`genofauna.com`, `grid.genofauna.com` certifié serveur à **`4 407 IG`**, GitHub Release + vitrine unique Unity 3D `Planète 96`).

---

## 1. Synthèse exécutive

- **Record cumulatif officiel (`10/10` graines OOD durcies `config/etape19f-unification-p4.toml`)** : **`4 407 IG`** (`P1b ✓ + P2 ✓ + P3 V2.3 ✓ + P4a ✓`) sur [`genomes/champion-palier4-19q.json`](../genomes/champion-palier4-19q.json), qui **survit intact jusque dans `archive-final` de la Vague 3**.
- **Champion `4/4` le plus complet (`archive-final`)** : **`4 387 IG`** (`149/149` câbles) sur [`genomes/champion-palier4-p3-100-19r.json`](../genomes/champion-palier4-p3-100-19r.json) — `P1b CIC 0,946 b` · `P2 93,0/100` (`4` slots) · **`P3 V2.3 100,0/100` (`100 %` saisie/cassage, `+61,8 u`)** · `P4a 77,8/100` (`Duo 90 %`, `0,41 u`, `+144,0 u`).
- **Robustesse en population finale (`unif19r`, Vague 3)** : **`11/11` lignées `4/4` confirmées en `10/10` graines OOD proviennent directement de `archive-final` / `population-final`**, dont le nouveau record `archive-final` [`genomes/champion-palier4-final-19r.json`](../genomes/champion-palier4-final-19r.json) (**`4 396 IG`**, `0,0 %` tués).
- **Certification serveur en direct (`POST /soumettre-record`, anti-triche déterministe)** : **`https://grid.genofauna.com/sante`** retourne `{"ok":true,"version":2,"profil":"v2-pur","moteur":"0.19.0","record_ig":4407}`.
- **Échelle cumulée & conservation** : **`22 880,4` heures-îlots simulées**, **`109 763` échanges Grille**, **`100 %` d'énergie exacte `Energie(i64)`** (`0` perte, `0` création).
- **Coût GCP Spot du Marathon du Nouvel An (`19p + 19q + 19r`)** : **`~2,93 €`** (`≤ 3,00 €`), **`0 €` résiduel** (seule `genofauna-relais-public` Always Free reste active).

---

## 2. Socle scientifique & technique (`19f → 19g → 19i`)

### `19f` — Audit honnête & durcissement OOD anti-triche ([`AUDIT-2026-12-29.md`](AUDIT-2026-12-29.md))
- Zéro essaim dans toutes les arènes OOD (`palier2`, `palier3`, `palier4`).
- `palier1` : exige `pct_emetteurs > 0` et distingue `P1a` (mono-canal) vs `P1b` (vrai 2-canaux `SigA ≠ SigB`).
- `palier2` : ordres contre-balancés `(Allié ↔ Tricheur)` + 3e individu neutre orthogonal imposant **`≥ 2` emplacements mémoire réels** (`delta_premier_vs_neutre ≥ 0,50 u`, ablation `≥ 80 %`).
- `palier3` V2.3 pur : retrait définitif de `[outils]` V1 dans `config/etape19f-unification-p4.toml` + obstacle bloquant OOD sur la trajectoire directe (`0 %` de cassage pour les sondes aveugles/oscillateurs).
- `palier4` : cône frontal `±60°` sur `Impulsion` dans `monde.rs`, départs aléatoires hors axe, gain énergétique net obligatoire (`≥ 15,0 u`), double ablation (`Solo` et `Partenaire figé`), `0,0/100` pour les génomes aveugles ou amputés.
- `score.rs` : suppression des bugs chimères inter-biomes, alignement du nombre de graines P2–P4 sur `--graines-fuite`.
- `mutation.rs` / `reproduction.rs` : purge propre des câbles inactifs, règles de plasticité orphelines et neurones morts.

### `19g` — Optimisation CPU bit-exacte, NEAT modulaire & POET V2
- **`19g-1` (bit-exact)** : `masque_entrees_lues` / `masque_entrees_connectees` (`u128`), `grille_armes`, cache `alphas_eligibilite`, coupe angulaire pré-`atan2`. Gains mesurés :
  - `benchmark_etape19f_cpu` : `13,151 s → 11,282 s` (**`×1,166` / `-14,2 %`**, `1 276,4` pas-îlot/s). *(Après `19g-2` `proba_greffage_modulaire = 0,25` : `10,191 s`, `1 413,1` pas-îlot/s, empreinte `107f4991093b2b59`.)*
  - `profiler_phases_etape17a` : `3 457,9 ms → 2 856,2 ms` (**`×1,211` / `-17,4 %`**).
- **`19g-2`** : greffage modulaire `croiser_genomes_modulaire`, parcimonie V2.1 (`proba_figer_synapse_plastique = 0,18`), POET V2 désaturé (`DIM_ENV_POET = 21`) et cohorte de transfert anti-bloat.

### `19i` — Grille Citoyenne V2 & `v0.19.0` en production
- Pool HTTP borné (`8` workers, `sync_channel(64)`) + worker dédié `/soumettre-record` (`sync_channel(8)`), `503` backpressure, anti-Slowloris.
- Isolation stricte par profil (`v2-pur`, `409 Conflict` sur profil incompatible), CORS configurable (`--cors-origine https://genofauna.com`), limitation d'auto-DoS Unity (`--intervalle-record-s`).
- Déployé en production sur **`https://grid.genofauna.com`** (`genofauna-relais-public`, `e2-micro` Always Free, Caddy HTTPS), **`https://genofauna.com`** (Cloudflare Workers Static Assets) et **Release GitHub [`v0.19.0`](https://github.com/emmanuelchauvin/Genofauna/releases/tag/v0.19.0)**.
- Client Unity 3D épuré : **`Planète 96` devient la vitrine unique** intégrant dès `t = 0` les 4 champions `4/4` et un **vrai omnivore évolué de la Vague 2** ([`genomes/omnivore-v2-19q.json`](../genomes/omnivore-v2-19q.json)).

---

## 3. Progression des campagnes GCP Spot (`19j → 19r`)

| Campagne | Durée sim. (h-îlots) | Échanges Grille | Percée principale vérifiée (`10/10` OOD durci) | Coût Spot est. |
| --- | ---: | ---: | --- | ---: |
| `p3v23bis` (`19j`) | `832,0 h` | `4 608` | **P3 V2.3 pur `79,0/100` + P4a `76,1/100`** (`champion-outils-coop-v23-19j.json`) | — |
| `unif19k` (`19k`) | `1 664,0 h` | `9 216` | **`P1b` (`1 346 IG`) + `P2 100,0/100`** (`POET comp_max = 1 553,6`) | — |
| `unif19l` / `19lbis` | `1 664,0 h` | `9 216` | Levée du frein `cout_portage_par_masse = 0,006` / `cout_impulsion = 0,025` ; G3/G4 | — |
| `unif19m` (`19m`) | `416,0 h` | `2 304` | **1er triple-badge Pur V2 `3 319 IG`** (`P1b+P2+P3`, `103` cab) + `P1b 1 372 IG ×4,16` | — |
| `unif19n` (`19n`) | `832,0 h` | `4 608` | **Record `P3 V2.3 100,0/100` (`+63,2 u`) + `P4a 53,1/100`** (`146` cab) | — |
| `unif19o` (`19o`) | `312,0 h` | `1 728` | **1re passerelle compacte `P1b+P2+P4a`** (`2 446 IG`, `132` cab) + `P4a 60,2` (`112` cab) | — |
| **`unif19p` (`19p`, 72 h)** | `1 248,0 h` | `6 912` | **HISTORIQUE : Palier 4 `4/4` (`4 390 IG` & `4 361 IG`)**, POET `69 222` fractures | `~0,98 €` |
| **`unif19q` (`19q`, 96 h)** | `1 664,0 h` | `9 216` | **Record absolu `4 407 IG`**, `8/12` `4/4`, POET `83 120` fractures (`65 537` coop) | `~1,30 €` |
| **`unif19r` (`19r`, 48 h)** | `832,0 h` | `4 608` | **`11/11` `4/4` en `archive-final`**, `4 396 IG` (`0 %` tués), **`P3 100/100` en `4/4` (`4 387 IG`)** | `~0,65 €` |

*(Marathon du Nouvel An `19p + 19q + 19r` : `0` préemption, `0` migrant refusé, `0` extinction, `100 %` énergie exacte `OK`, **`~2,93 €`** au total.)*

---

## 4. Palmarès officiel des génomes archivés (`10/10` graines OOD durcies)

| Fichier (`genomes/`) | Origine | `IG` (10g) | `IG` relais live | Câbles / Cachés | Survie (`%` tués) | `P1b` (`CIC` / relais) | `P2` (`Δd` / slots) | `P3 V2.3` (cass. / gain) | `P4a` (Duo / Solo / figé / gain) | Empreinte |
| --- | --- | ---: | ---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| [`champion-palier4-19q.json`](../genomes/champion-palier4-19q.json) | `19q` `aride` *(survivant `19r` final)* | **`4 407`** | `4 403` | `174 / 31` | `×2,98` (`1,5 %`) | `0,416 b` / `0,551` | `93,8` (`+4,38 u` / `3`) | `86,5` (`70 %` / `+40,3 u`) | `81,3` (`100 %` / `0 %` / `0 %` / `+158,7 u`) | `9ac08c8998214662` |
| [`champion-palier4-final-19r.json`](../genomes/champion-palier4-final-19r.json) | `19r` `aride` `tfinal` | **`4 396`** | `4 393` | `163 / 29` | `×2,58` (`0,0 %`) | `0,707 b` / `0,724` | `60,4` (`+2,44 u` / `4`) | `72,0` (`60 %` / `+35,8 u`) | `82,4` (`100 %` / `0 %` / `0 %` / `+160,0 u`) | `5fddace9f01fc859` |
| [`champion-palier4-19p.json`](../genomes/champion-palier4-19p.json) | `19p` `aride` *(survivant `19q` final)* | **`4 390`** | — | `138 / 24` | `×2,36` (`3,5 %`) | `0,921 b` / `0,962` | `50,0` (`+0,92 u` / `3`) | `65,0` (`50 %` / `+32,5 u`) | **`82,7`** (`100 %` / `0 %` / `0 %` / `+160,0 u`) | `f550543a34de85c4` |
| [`champion-palier4-p3-100-19r.json`](../genomes/champion-palier4-p3-100-19r.json) | `19r` `aride` `tfinal` | **`4 387`** | `4 405` | `149 / 27` | `×2,35` (`2,5 %`) | `0,946 b` / `0,566` | `93,0` (`+3,57 u` / `4`) | **`100,0`** (`100 %` / `+61,8 u`) | `77,8` (`90 %` / `0 %` / `0 %` / `+144,0 u`) | `3f22e08ef72545e0` |
| [`champion-palier4-poet-19r.json`](../genomes/champion-palier4-poet-19r.json) | `19r` POET `foret_n1` `tfinal` | **`4 377`** | **`4 407`** | `138 / 24` | `×2,40` (`3,0 %`) | `0,974 b` / `0,900` | `73,7` (`+2,38 u` / `4`) | `93,0` (`90 %` / `+56,9 u`) | `75,6` (`90 %` / `0 %` / `0 %` / `+144,0 u`) | `bf4b922011478a8d` |
| [`champion-palier4-final-19q.json`](../genomes/champion-palier4-final-19q.json) | `19q` `polaire` `tfinal` | `4 369` | — | `145 / 26` | `×2,09` (`2,0 %`) | `0,797 b` / `0,881` | **`100,0`** (`+4,29 u` / `4`) | `79,0` (`70 %` / `+43,9 u`) | `76,9` (`90 %` / `0 %` / `0 %` / `+144,0 u`) | `51093762669ab3a1` |
| [`champion-palier4-p2-100-19p.json`](../genomes/champion-palier4-p2-100-19p.json) | `19p` `polaire` `t=16h` | `4 361` | — | `149 / 28` | `×2,18` (`3,0 %`) | `0,814 b` / `0,803` | **`100,0`** (`+12,69 u` / `5`) | `65,0` (`50 %` / `+32,0 u`) | `76,7` (`90 %` / `0 %` / `0 %` / `+142,0 u`) | `02c71cba2a400ad8` |
| [`champion-palier4-p3-95-19q.json`](../genomes/champion-palier4-p3-95-19q.json) | `19q` `savane` `tfinal` | `4 268` | — | `163 / 27` | `×1,90` (`1,5 %`) | `0,357 b` / `0,108` | **`100,0`** (`+12,28 u` / `2`) | `95,5` (`90 %` / `+54,0 u`) | `54,0` (`50 %` / `0 %` / `0 %` / `+73,8 u`) | `34cbdc48cf187299` |
| [`omnivore-v2-19q.json`](../genomes/omnivore-v2-19q.json) | `19q` `foret` `tfinal` *(vitrine)* | — | — | `149 / 26` | — | — | `fw = 0,519` | — | `regime = 0,520`, `5` desc. | — |

*(Note sur l'écart de quelques points entre `10g` local et `IG` relais live : le relais public revérifie les soumissions sur son nombre de graines par défaut — 5 graines déterministes — contre `10` graines pour notre audit local durci. Tous les champions passent `Palier 4` dans les deux cas.)*

---

## 5. Avancée anticipée Étape `20a` & Rejeux Unity 3D

- **Découpage modulaire bit-exact de `monde.rs` (`7f1f78b`)** : `13 911` lignes scindées en **10 sous-modules** dans `crates/genofauna-core/src/monde/` (`mod.rs`, `ecologie.rs`, `empreinte.rs`, `migration.rs`, `objets.rs`, `perception.rs`, `physique.rs`, `reproduction.rs`, `social_culture.rs`, `tests.rs`), visibilité interne `pub(super)`, API publique et empreintes intactes.
- **Correctif décodage `.gfrj` CTRNN (`82ee232`)** : `lire_description` dans `crates/genofauna-core/src/rejeu.rs` bascule vers `Cerveau::nouveau_ctrnn` si des auto-boucles ou cycles cachés CTRNN sont présents (+ test unitaire).
- **8 rejeux Unity 3D `.gfrj` vérifiés** (`rejeu-info`, `fin : oui`, `1 201` images, `120 s`) générés dans `target/rejeux-v019/`, incluant `palier4-4407ig-19q` (`58,6 Mo`), `palier4-p3-100-19r` (`62,6 Mo`), `palier4-p3-95-19q` (`46,4 Mo`), `palier4-4390ig-19p` et `palier4-4361ig-p2-100-19p`.

---

## 6. Commandes de reproductibilité

```bash
# Record cumulatif 4 407 IG (4/4 P1b+P2+P3+P4a, 10/10 graines durcies) :
cargo run --release -p genofauna-lab -- score --config config/etape19f-unification-p4.toml --genome genomes/champion-palier4-19q.json --graines-fuite 10
cargo run --release -p genofauna-lab -- palier2 --config config/etape19f-unification-p4.toml --genome genomes/champion-palier4-19q.json --graines 10
cargo run --release -p genofauna-lab -- palier3 --config config/etape19f-unification-p4.toml --genome genomes/champion-palier4-19q.json --graines 10
cargo run --release -p genofauna-lab -- palier4 --config config/etape19f-unification-p4.toml --genome genomes/champion-palier4-19q.json --graines 10

# Champion 4/4 le plus complet (4 387 IG, archive-final, P3 100/100 + P2 93 + P4a Duo 90 %) :
cargo run --release -p genofauna-lab -- score --config config/etape19f-unification-p4.toml --genome genomes/champion-palier4-p3-100-19r.json --graines-fuite 10

# Vérifications complètes :
node --check web/app.js
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace   # 454 passés (334 core + 11 ffi + 109 lab), 0 échec
```
