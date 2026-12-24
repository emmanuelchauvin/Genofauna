# Preuves de validation — Étape 14 (Évolution ouverte SOTA, Mode Grille distribué & POET)

Date : 23–24 décembre 2026  
Spécification : [`docs/Etape-14.md`](Etape-14.md)  
Code : `crates/genofauna-core/src/{genome.rs,config.rs,mutation.rs,culture.rs,telemetrie.rs,monde.rs,lib.rs}`, `crates/genofauna-lab/src/{archipel.rs,palier1.rs,playback.rs,grille.rs,poet.rs,main.rs}`, `config/{etape14a-modulaire.toml,etape14d-pression-haute.toml,etape14e-stereo.toml}`, `scripts/{lancer_grille_locale.ps1,lancer_poet.ps1}`, `scripts/gcp/{bootstrap-linux.sh,deployer-grille-gcp.ps1,rapatrier-resultats-gcp.ps1,arreter-grille-gcp.ps1}`, `genomes/champion-palier1-14e.json`.

---

## 1. Vérification logicielle et invariants

- `cargo fmt --all` : conforme.
- `cargo clippy --workspace --all-targets -- -D warnings` : **0 avertissement**.
- `cargo test --workspace` : **`359 / 359` tests Rust au vert** (`283` `genofauna-core` + `8` `genofauna-ffi` + `68` `genofauna-lab`), incluant :
  - mutations bilatérales (`symetriser_circuit`) et modulaires (`dupliquer_module`), zéro tirage consommé à `0.0` (empreintes historiques `1–13` strictement inchangées) ;
  - suivi d'activité évolutive de **Bedau** (`SuiviBedau` / `MetriquesBedau`, 100 % lecture seule) ;
  - audition stéréo bilatérale opt-in **14e** (`culture.audition_stereo = false` par défaut, 4 entrées physiques d'oreilles `EcouteAGauche/Droite`, `EcouteBGauche/Droite`, différence de niveau interaurale `0,5 × (1 ± sin Δθ)`, miroir direct dans `symetriser_circuit`) ;
  - épreuve automatisée **`genofauna-lab palier1`** (validée sur `genomes/etalon-palier1.json` : `CIC = 0,677 b`, `diff A/B = 0,414`, `dir A = -0,131 / B = +0,175` → `PALIER 1 ATTEINT`) ;
  - Mode Grille **HTTP/1.1 + JSON** (`grille-relais` + `grille-noeud` avec reprise Spot `--reprendre`, routes `/`, `/sante`, `/etat`, `/migrants`, `/tirer`) et repli **`--dossier-partage`** sans serveur ;
  - méta-évolution ouverte **POET** (`genofauna-lab poet`, bornes `ReglesPoet`, Critère Minimal et égalité stricte parallèle vs séquentiel).
- **Conservation exacte de l'énergie (`Energie(i64)`)** : vérifiée à chaque pas et sur **100 % des runs locaux et cloud** (`2 000 000,0 / 2 000 000,0` exact sur tous les archipels, nœuds Grille et niches POET, y compris sur les `640,7 h` simulées du Méga-Run GCP).

---

## 2. Étude d'ablation multi-graines (`N = 5` graines × `4` biomes = `20` paires appariées)

Protocole (`target/ablation-14d-5graines`, `10` archipels de `1 h` simulée = `40` biomes + `40` tests causaux de `playback`, graines `401–404`, `1401–1404`, `2401–2404`, `3401–3404`, `4401–4404`, énergie exacte `10/10`) comparant **Baseline 13b** (`0.0 / 0.0`) vs **Modulaire 14a** (`proba_symetriser_circuit = 0.04`, `proba_dupliquer_module = 0.02`) :

| Métrique *(moy ± σ, N = 20 paires)* | Baseline 13b | **Modulaire 14a** | Delta | Victoires | `t(19)` | `p`-value *(bilat.)* |
|---|---:|---:|---:|---:|---:|---|
| **Activité nouvelle de Bedau (`A_nouv`)** | `198,5 ± 38,6` | **`257,0 ± 58,9`** | **`+58,6` (+29,5 %)** | **`20 / 20`** | `+6,36` | **`< 0,00001` \*\*\*** |
| **Complexité effective MODES** | `71,06 ± 6,66` | **`82,83 ± 8,38`** | **`+11,77` (+16,6 %)** | **`19 / 20`** | `+5,60` | **`0,00002` \*\*\*** |
| **Câbles actifs** *(sans bloat)* | `36,82 ± 2,27` | **`42,39 ± 2,99`** | **`+5,57` (+15,1 %)** | **`19 / 20`** | `+7,59` | **`< 0,00001` \*\*\*** |
| **Neurones cachés actifs** | `12,83 ± 1,30` | **`14,55 ± 1,49`** | **`+1,72` (+13,4 %)** | **`18 / 20`** | `+4,39` | **`0,00031` \*\*\*** |
| **Espèces biologiques actives** | `36,37 ± 7,99` | **`43,23 ± 11,45`** | **`+6,86` (+18,9 %)** | **`15 / 20`** | `+3,99` | **`0,00079` \*\*\*** |
| **Facultés actives combinées (`/8`)** | `5,12 ± 0,09` | **`5,18 ± 0,09`** | **`+0,05`** | `12 / 20` | `+2,58` | **`0,018` \*** |
| **`CIC` causal playback (bits)** | `0,091 ± 0,05` | **`0,132 ± 0,08`** | **`+0,041` (+45 %)** | `11 / 20` | `+1,94` | `0,067` *(tendance)* |
| **Paires `CapSignal ≥ 2` (%)** | `7,13 ± 7,12` | **`9,23 ± 7,87`** | `+2,10` | `11 / 20` | `+1,05` | `0,307` *(ns à 1 h)* |

Complété par le **test A/B contrôlé `2 h`** (`target/test-14a-ab-baseline-2h` vs `target/test-14a-ab-modulaire-2h`, graines `401–404`) confirmant un gain **`+89 %`** sur le `CIC` moyen (`0,069 → 0,131 b`, pic **`0,252 b`** en Aride) et `CapSignal ≥ 2` à **`20,4 %`** en Savane (vs `0,8 %`), puis le **run continu `24 h` en 14a** (`target/validation-etape14a-modulaire-24h`, `1 h 23` réelles, `16 129` migrations, empreinte `5519ed749fee2e96`) :
- **Nouveau record absolu de complexité MODES** : **`96,6`** *(pic **`141,0`** en Savane)* ;
- **Profondeur cérébrale** : **`8,44 – 8,98`** sur les 4 biomes, `τ = 54,4 – 57,5 s` ;
- **Activité évolutive de Bedau** : **`5 974 – 12 138`** nouvelles composantes adaptatives par biome sur `24 h` (`A_tot = 1 648 – 1 828`, `A_moy = 27,9 – 45,8`) ;
- **Survie `fuite` vs étalon** : **`290,3 s` vs `97,9 s` → `×2,97 [OK]`** ; `Polaire` à `CIC = 0,182 b`, `33,8 %` répondants, `diff A/B = 32,2 pts [OK]`.

---

## 3. Tournois inter-époques (`100 h` et `24 h`)

Commande `genofauna-lab tournoi` (`5` graines, `600 s`, face à `genomes/proies-5a.json` et `genomes/carnivore-meute-10.json`) :

- **Run continu `100 h` (`target/grand-run-etape13b-100h/savane`, époques `6, 24, 48, 72, 96 h`)** :
  - `proie 72 h` atteint **`592,0 s` (`×1,50` la proie 5a)** avec **`0 %` tuées face aux 6 prédateurs** (`amorce`, `6 h`, `24 h`, `48 h`, `72 h`, `96 h`) ;
  - `proie 48 h` (`588,9 s`, `×1,49`) et `proie 96 h` (`564,8 s`, `×1,43`) limitent tous les prédateurs à `≤ 1 %` tuées ;
  - `préd. 72 h` est le prédateur le plus létal contre les proies anciennes (`7 %` tuées sur `proie 6 h` vs `0–1 %` sur `48–96 h`), démontrant une course aux armements active.
- **Run `14a 24 h` (`target/validation-etape14a-modulaire-24h/savane`, époques `2, 6, 12, 18, 22 h`)** :
  - `proie 6 h` atteint **`592,7 s` (`×1,50`)**, `proie 12 h` `563,8 s` (`×1,43`), `proie 22 h` `525,8 s` (`×1,33`).

---

## 4. Validation du Mode Grille distribué (14b) & Résilience réseau

1. **Résilience HTTP (`target/validation-14d-volet1-resilience`)** : coupure brutale du processus `grille-relais` en plein run de `res-alpha` et `res-beta`, suivie d'un redémarrage après `2 s` → **0 crash**, reprise automatique transparente des échanges (`+12/-18` et `+18/-18`, `0` refusé), `energie_exacte = true` sur les deux nœuds.
2. **Repli `--dossier-partage` (sans serveur)** : `nas-1` dépose `9` migrants atomiquement (`.tmp → rename`), `nas-2` les consomme intégralement en asynchrone (`+9/-9`, `0` refusé), `energie_exacte = true`.
3. **Test live multi-processus hétérogène (`target/test-grille-14b-smoke`)** : 1 relais HTTP + `pc-alpha` (terrestre/meute) + `pc-beta` (oiseaux/requins) → `24` échanges, `0` refusé, `GET /etat` et `GET /` validés.

---

## 5. Validation POET (14c) & Cluster hétérogène 3 nœuds Grille + POET

1. **Test POET autonome (`target/test-poet-14c-smoke`, `8` niches `160 × 160`, `6 × 300 s`, `124 s` réelles)** :
   - Viabilité Critère Minimal : `5/8 → 8/8` niches viables ;
   - `21` transferts de cohortes + `3` remplacements lamarckiens ;
   - `2` nouveaux environnements admis au Critère Minimal, dont le **vainqueur final `poet_it2_n10`** (`score = 0,672`, complexité MODES **`103,1`**, Bedau `+76`, énergie exacte `OK`).
2. **Cluster hétérogène 3 nœuds connectés sur le même relais HTTP (`target/validation-14d-volet4-cluster`, `11 min` réelles, `14` mondes en parallèle, `4 813` créatures vivantes simultanées)** :
   - **Relais HTTP (`127.0.0.1:17880`)** : **`212` échanges totaux**, `0` refusé, **`energie_exacte = true` sur `3/3` nœuds** ;
   - **`noeud-equilibre`** (`4` îlots `2 h`, `+78/-96` migrants Grille) : complexité MODES moyenne **`93,47`** *(soit **`+13,6 %`** par rapport au même archipel `14a` isolé à `2 h` = `82,3` !)*, **`4/4` biomes avec différenciation `SigA/SigB` `[OK]`** (jusqu'à `0,131` / `24,5 pts`), Bedau `A_nouv = 2 493`, survie **`×2,80 [OK]`** ;
   - **`noeud-pression`** (`4` îlots haute pression `config/etape14d-pression-haute.toml`, `+86/-96` migrants Grille) : complexité MODES moyenne **`95,80`**, `18–20` carnivores actifs par îlot (`6,7 %` tuées en `fuite`), Bedau `A_nouv = 2 454`, survie **`×2,88 [OK]`** ;
   - **`noeud-poet`** (`6` niches co-évolutives connectées au relais) : complexité MODES moyenne **`105,20`**, pic **`119,2`** (`aride_n3`), `9` remplacements lamarckiens + `1` nouvel environnement admis.

---

## 6. Extension 14e (Audition stéréo bilatérale) & Méga-Run nocturne GCP (`640,7 h` simulées)

### 6.1 Test A/B local `2 h` Mono vs Stéréo (`config/etape14e-stereo.toml`)
Dans la formulation mono (`14a–14d`), un seul scalaire `CapSignal` partagé entre `EcouteA` et `EcouteB` exigeait une porte non-linéaire XOR à 4 neurones cachés pour réagir directionnellement de façon différenciée aux deux canaux. L'extension opt-in **14e** (`culture.audition_stereo = true`, 100 % physique et agnostique) ajoute deux oreilles bilatérales par canal (`EcouteAGauche/Droite`, `EcouteBGauche/Droite`, différence de niveau interaurale `0,5 × (1 ± sin Δθ)`), appairées en miroir dans `symetriser_circuit`.

Sur un test A/B contrôlé `2 h` (`target/test-14e-ab-mono-2h` vs `target/test-14e-ab-stereo-2h`, énergie exacte `2 000 000 / 2 000 000`) :
- **`CIC` causal moyen** : **`×3,25`** (`0,064 → 0,208 bit`) ;
- **Premier franchissement spontané du seuil `CIC ≥ 0,30 bit`** : Savane atteint **`0,358 bit [OK]`** en 2 h (battant l'étalon `0,304 bit`) ;
- **Différenciation `SigA/SigB`** : **`4/4` biomes `[OK]`** (jusqu'à `55,9 pts`), survie **`×2,95 [OK]`**, et adoption spontanée des paires stéréo `B_G + B_D` à **`46,9 %`** en 2 h.

### 6.2 Méga-Run nocturne distribué sur Google Cloud (`genofauna`, `24` vCPUs, `0` préemption)
Déployé en autonomie sur **Google Cloud Platform** (projet `genofauna`, crédit Essai Gratuit `$300`, zéro surcoût hors crédit — **toutes les VMs et tous les disques supprimés dès la fin du run**, vérifié à `0` instance / `0` disque) via `scripts/gcp/deployer-grille-gcp.ps1` :
- **Topologie** : `1` relais HTTP `e2-micro` (`us-central1-a`) + `3` workers `c2d-highcpu-8` Spot (`europe-west1-b`, `europe-west4-a`, `europe-west1-c`) = **`24` vCPUs saturés à 100 %**, **`24` mondes en parallèle**, **`5` nœuds** connectés en VPC privé (`10.128.0.0/9`), **zéro préemption Spot**, résultats rapatriés dans `target/gcp-mega-run/` (`432` fichiers, `relais-etat-final.json`).

| Nœud GCP | Config / Rôle | Durée simulée | Pop. finale | Espèces moy. | Complexité MODES moy. *(pic)* | Bedau `A_nouv` cumulé | Échanges Grille (`+reçus/-env.`) | Énergie exacte |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| **`eu1-mix-1`** | 14a Modulaire (`4` îlots) | `120,0 h` | `1 726` | `55,8` | `106,8` | `194 050` | `+944 / -2 876` | ✅ |
| **`eu1-mix-2`** | 14e Stéréo (`4` îlots) | `120,0 h` | `1 520` | `48,0` | `175,6` *(pic `450,1`)* | `157 910` | `+2 806 / -2 876` | ✅ |
| **`eu4-stereo-1`** | 14e Stéréo (`4` îlots) | `120,0 h` | `1 545` | `41,8` | `214,4` *(pic `481,7`)* | `137 751` | `+2 818 / -2 876` | ✅ |
| **`eu4-stereo-2`** | 14e Stéréo (`4` îlots) | `120,0 h` | `1 338` | `43,0` | **`339,4`** *(Savane `420,1`, pic `525,0`)* | `131 873` | `+2 810 / -2 876` | ✅ |
| **`eu1c-poet`** | POET 14e Stéréo (`8` niches, `120` it.) | `160,7 h` *(cumul)* | `1 558` | `22,6` | `277,5` *(pic **`753,7`**)* | `673` | `+0 / -2` *(relais)* | ✅ |
| **TOTAL GRILLE** | **`24` mondes / `24` vCPUs** | **`640,7 h`** | **`7 687`** | — | **pic `753,7`** | **`622 257`** | **`11 760` échanges (`0` refus stéréo)** | **`5 / 5` ✅** |

**Faits marquants du Méga-Run** :
- **Complexification ouverte sans plateau sur `120 h` (`~11 000` générations)** : la complexité MODES moyenne grimpe jusqu'à **`339,4`** (`420,1` en Savane `eu4-stereo-2`, `182,9` câbles actifs, `44,8` neurones cachés actifs, profondeur `9,41`, pic **`753,7`** en POET), soutenue par **`622 257` innovations adaptatives de Bedau** ;
- **Adoption quasi-totale de l'audition stéréo** : `88–93 %` des créatures câblent spontanément les paires bilatérales d'oreilles (`PairA/B` jusqu'à `89,3 % / 93,2 %`), et POET atteint un pic d'information mutuelle `max_im_bits = 0,913 bit` ;
- **Écosystèmes Grille & POET à forte différenciation** : `eu4-stereo-1/savane` atteint `CIC = 0,326 bit [OK]` et `diff A/B = 31,9 pts [OK]` ; dans `eu1c-poet`, `savane_n0` présente un évitement directionnel fort sur les deux canaux (`dir A = −0,250`, `dir B = −0,261`), `savane_v4` (`Survie ×2,96`, `dir A = −0,093`, `diff A/B = 0,106`), et `aride_v7` franchit **tous les critères du Palier 1 à l'échelle de l'écosystème complet** (`n = 433` à `obs = 45 s` : `Survie ×2,78 [OK]`, `CIC = 0,586 b [OK]`, `diff A/B = 0,535 / 76,6 pts [OK]`, `dir B = −0,030 [OK]`).

---

## 7. Victoire officielle sur le « Palier 1 » par 100 % pure évolution (`genomes/champion-palier1-14e.json`)

La lignée dominante 100 % évoluée issue de `eu1c-poet/aride_v7` a été archivée **sans aucune retouche manuelle** dans [`genomes/champion-palier1-14e.json`](../genomes/champion-palier1-14e.json) (`rayon = 1,265`, `3` paires d'yeux, `regime = 0,002`, `machoire = 1,0`, `aquatique = 1,0`, `venin = 0,576`, `100` câbles actifs / `341` totaux, `24` neurones cachés CTRNN avec `τ_moy = 28,48 s` et `τ_max = 120,0 s`, `10` câbles d'écoute actifs incluant les oreilles stéréo `EcouteBGauche`, `EcouteBDroite`, `EcouteAGauche`, `EcouteA`, `EcouteB`).

Validation officielle via **`genofauna-lab palier1`** (`10` graines × `600 s`, face à `genomes/etalon-palier1.json` et `genomes/carnivore-meute-10.json`, export `target/gcp-mega-run/palier1-champion-officiel.json` et `playback-champion-officiel.json`) :

| Critère du Palier 1 (`docs/ROADMAP.md`) | Statut | Étalon fait main (`etalon-palier1.json`) | **Champion 100 % évolué (`champion-palier1-14e.json`)** |
|---|:---:|---:|---:|
| **1. Battre l'étalon en survie écologique (`fuite`, `10` graines)** | **✅ VALIDÉ** | `91,8 s` (`2,5 %` tuées) | **`543,5 s` (`0,0 %` tuées) → `×5,92 [OK]`** |
| **2. `CIC causal ≥ 0,30 bit` (playback causal, `n = 163`)** | **✅ VALIDÉ** | `0,304 bit` | **`1,006 bit [OK]` (`×3,31` l'étalon !)** |
| **3. Différenciation causale `SigA` vs `SigB`** | **✅ VALIDÉ** | `0,414` | **`0,392` (`98,8 pts`) `[OK]`** *(0,0 % sur `A` vs 97,5–100,0 % sur `B`)* |
| **4. Effet directionnel bilatéral cohérent (`≥ 0,030`)** | **✅ VALIDÉ** | `−0,131 / +0,175` | **`dir B = −0,093 [OK]`** *(`B_G = −0,140`, `B_D = −0,047`, `AB_centre = 0,000`)* |
| **5. Open-endedness SOTA (Bedau, ablation `N = 5`, tournois `100 h`, Grille + POET)** | **✅ VALIDÉ** | — | Bedau `20/20` (`p < 10⁻⁵`), MODES `19/20` (`p = 2×10⁻⁵`), **`640,7 h` GCP / `622 257` innovations** |

**Comportement émergent remarquable observé au playback causal (`playback-champion-officiel.json`)** :
- Sur `A_gauche` et `A_droite` : **silence moteur et vocal complet (`0,0 %` répondants)** — séparation franche entre les deux canaux (`98,8 pts`) ;
- Sur `B_gauche` et `B_droite` : **évitement directionnel bilatéral cohérent (`Δatt = −0,140` à gauche, `−0,047` à droite, symétrie exacte `0,000` au centre `AB_centre`)** couplé à un **relais vocal latéralisé émergent** (`B_gauche → inhibition ΔB = −0,096` vs `B_droite → fort relais ΔB = +0,615`, `100 %` répondants écho) ;
- **Verdict officiel `genofauna-lab palier1`** : **`PALIER 1 ATTEINT`** (`survie_validee: true`, `communication_validee: true`, `palier1_atteint: true`).

**Conclusion Étape 14 :** **5 / 5 critères officiels validés** sans aucune sémantique ni comportement scripté, sur PC local et en Grille cloud distribuée (`640,7 h` simulées, énergie exacte `100 %`). L'Étape 14 est **clôturée avec succès** et ouvre la voie à l'**Étape 15 (Grande refonte 3D, jeu distribuable & site Web)**.
