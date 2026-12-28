# Preuves de validation — Étape 19a–19c : **Palier 2 (*Fast Weights* OOD) validé par 100 % pure évolution**

Date : 28 décembre 2026  
Champion archivé : [`genomes/champion-social-palier2-19c.json`](../genomes/champion-social-palier2-19c.json)  
Config : [`config/etape19-chasse-palier2.toml`](../config/etape19-chasse-palier2.toml)  
Campagne cloud : `p2v22c-20261228` (`24` vCPUs Spot `c2d-highcpu-8`, `~607` heures-îlots, `0` préemption, `5/5` énergie exacte `OK`, VMs temporaires supprimées → `0 €` résiduel).

---

## 1. Démarche scientifique & correction successive des 3 verrous (`19a → 19b → 19c`)

Chaque itération a isolé et levé un verrou mesuré empiriquement, **100 % opt-in** (toutes les empreintes historiques `1–18` intactes) et **sans aucune règle sociale codée dans `MemoireRapide`** :

| Incrément | Diagnostic empirique | Correctif minimal (100 % opt-in) | Résultat mesuré |
|---|---|---|---|
| **19a** *(commit `7e118fe`)* | Biais `moy(sig_tricheur[1] - sig_allie[1]) = +0,375` dans `PAIRES_OOD` + auto-effacement de `MemoireRapide` au repos (`49,9 %` de portes `biais > 0,25`, `0 / 4 358` `Valence → Memoire*`) | Contre-balancement exact `(sa, st)` **et** `(st, sa)` dans `palier2.rs` (`E[Δsig] = [0, 0, 0]`) + `ecriture_modulee_par_saillance` | Faux positif `#2821638` ramené de `+1,11 u` à `−0,96 u` (`chute 0,0 %`) ; run `24 h` : `fw > 0,05 = 88,8 %`, mais `biais_memoire_val0 = −0,974` saturé mort |
| **19b** *(commit `ec714fe`)* | `biais_memoire_val0 = 0,0` produisait `v0 = −1,0` saturé (gradient nul) + gradient écologique `allié (+) vs tricheur (−)` trop faible | `encodage_valeur_centre` (`biais = 0,0 ⇒ v = 0,0`, bornage `[−0,9 ; +0,9]`) + `ecologie_sociale_repetee` (tempérament indépendant de `signature_individuelle(id)`) | Run GCP Spot `p2v22b-20261228` (`~693` h-îlots) : **`bv0 = −0,054`**, **`mean_fw = 0,410`**, premières **3 lignées à `chute ablation = 100,0 %`** (`Δd = −0,21 u`), mais `0` câble `ValenceInterne → MemoireValEcrire0` |
| **19c** *(commit `16c46e9`)* | Double co-découverte simultanée `ValenceInterne → MemoireValEcrire0` **et** `MemoireG/D → Sortie` trop improbable à l'aveugle | `ecriture_par_neuromodulateur` : couple directement le signal biologique `M(t)` comme 3ᵉ facteur d'écriture (exact analogue de V2.1 `Δw ∝ M(t) · e_ij(t)`, zone morte `0,10`) | Run local `4 h` : **`MemoireG/D` `×3,2` (`29 → 93`)**, `MemoireVal0` `0 → 34` dès `6 min 29 s` → **VALIDATION PALIER 2 sur `p2v22c-20261228`** |

---

## 2. Bilan global du run GCP Spot `p2v22c-20261228` (`~607` h-îlots)

| Nœud | Volume | Population / état | Migrations locales | Échanges Grille *(refusés)* | Énergie exacte |
|---|---|---:|---:|---:|:---:|
| `eu1-p23-1` | `35 h` × 4 îlots | `140 h-îlots` | `23 076` | `+813 / -840` (`0`) | **OK** |
| `eu1-p23-2` | `35 h` × 4 îlots | `140 h-îlots` | `23 060` | `+811 / -840` (`0`) | **OK** |
| `eu4-p23-1` | `35 h` × 4 îlots | `140 h-îlots` | `23 044` | `+834 / -840` (`0`) | **OK** |
| `eu4-p23-2` | `35 h` × 4 îlots | `140 h-îlots` | `21 681` | `+781 / -838` (`35`) | **OK** |
| `eu1c-poet` | `35 it` × 8 niches | **`comp max = 992,0` *(nouveau record POET)*** | — | — | **OK** |

*(Ancien record POET : `870,1` sur `meganuit18` ; **nouveau record absolu `992,0`** en `22 min` !)*

---

## 3. Preuve causale anti-triche **Palier 2 (*Fast Weights* OOD, `--graines 10`)**

Sur `1 067` candidats uniques scannés (tous avec lecture `MemoireRapide` active, **sans table `memoire_sociale`**, protocole OOD contre-balancé `(sa, st)` **et** `(st, sa)` sur `4` paires inédites, `E[Δsig] = [0, 0, 0]`) :

| Génome (`--graines 10`) | Origine | Dist. Allié | Dist. Tricheur | **`Δd`** *(seuil ≥ +1,50 u)* | L1 cmd | **Chute ablation** *(seuil ≥ 80 %)* | Score `palier2` | Verdict |
|---|---|---:|---:|---:|---:|---:|---:|:---:|
| `herbivore-terrestre-10.json` *(témoin)* | Étape 10 | `8,38 u` | `8,38 u` | `+0,00 u` | `0,000` | `0,0 %` | `0,0 / 100` | Témoin négatif |
| `champion-palier1-14e.json` *(témoin)* | Étape 14e | `10,76 u` | `10,76 u` | `+0,00 u` | `0,000` | `0,0 %` | `0,0 / 100` | Témoin négatif |
| `champion-outils-palier3-18ab.json` *(témoin)* | Étape 17/18ab | `0,00 u` | `0,00 u` | `+0,00 u` | `0,000` | `0,0 %` | `0,0 / 100` | Témoin négatif |
| **[`champion-social-palier2-19c.json`](../genomes/champion-social-palier2-19c.json)** (`#1394532`) | **`eu1c-poet / foret_n1`** | **`16,56 u`** | **`21,55 u`** | **`+4,99 u`** | `0,039` | **`100,0 %`** | **`67,3 / 100`** | **VALIDÉ ✓** |
| Fratrie `#1392359` | `eu1c-poet / foret_n1` | `9,12 u` | `13,97 u` | **`+4,85 u`** | `0,028` | **`100,0 %`** | **`66,7 / 100`** | **VALIDÉ ✓** |
| Fratrie `#1396411` | `eu1c-poet / foret_n1` | `18,01 u` | `20,82 u` | **`+2,81 u`** | `0,031` | **`100,0 %`** | **`47,5 / 100`** | **VALIDÉ ✓** |
| Fratrie `#1396279` | `eu1c-poet / foret_n1` | `15,02 u` | `17,41 u` | **`+2,39 u`** | `0,134` | **`100,0 %`** | **`46,7 / 100`** | **VALIDÉ ✓** |
| Fratrie `#1394367` | `eu1c-poet / foret_n1` | `8,31 u` | `10,17 u` | **`+1,86 u`** | `0,011` | **`100,0 %`** | **`30,8 / 100`** | **VALIDÉ ✓** |
| Fratrie `#1394497` | `eu1c-poet / foret_n1` | — | — | **`+1,59 u`** | `0,053` | **`100,0 %`** | **`29,0 / 100`** | **VALIDÉ ✓** |
| Fratrie `#1394576` | `eu1c-poet / foret_n1` | — | — | **`+1,51 u`** | `0,018` | **`100,0 %`** | **`25,6 / 100`** | **VALIDÉ ✓** |

### Circuit pur 100 % évolué sur [`genomes/champion-social-palier2-19c.json`](../genomes/champion-social-palier2-19c.json)
- `capacite_memoire_rapide = 0,585`, `174` câbles actifs, `40` neurones cachés CTRNN ;
- **Câblage croisé Braitenberg social bilatéral émergent** (sans aucun script) :
  - `MemoireGauche → Sortie Droite (+0,610)` ;
  - `MemoireDroite → Sortie Gauche (+0,816)` ;
- Souvenir positif (allié) → rapprochement ; souvenir négatif (tricheur/parasite) → évitement net (`+4,99 u`, soit **`3,3×`** le seuil requis) ; ablation de `MemoireRapide` → **`Δ = 0,000 u` (`chute = 100,0 %`)**.

### Commande de reproduction exacte (3 secondes sur tout PC)
```bash
cargo run --release -p genofauna-lab -- palier2 --config config/etape19-chasse-palier2.toml --genome genomes/champion-social-palier2-19c.json --graines 10
```

---

## 4. État officiel de Genofauna (**4 / 4 badges OOD validés par pure évolution**)

- **Badges OOD isolés (`10/10` graines, `0,0 u` / `100 %` ablation)** :
  - **`P1 Vocal ✓`** (`1 439 IG` — [`genomes/champion-palier1-14e.json`](../genomes/champion-palier1-14e.json))
  - **`P2 Social Fast Weights ✓`** (**`67,3 / 100`, `Δd = +4,99 u`, `100 %` ablation** — [`genomes/champion-social-palier2-19c.json`](../genomes/champion-social-palier2-19c.json))
  - **`P3 Outils simples ✓`** (`100,0 / 100` — [`genomes/champion-outils-palier3-18ab.json`](../genomes/champion-outils-palier3-18ab.json))
  - **`P4 Coopération sur objet lourd ✓`** (`82,9 / 100` — [`genomes/champion-coop-palier4-18v2.json`](../genomes/champion-coop-palier4-18v2.json))
- **Record cumulatif `IG` (verrou strict `0 → k` sur un même génome)** : **`2 348 IG` (Palier 2 cumulatif : `P1 vocal ✓ · P2 social ✓`)** sur [`genomes/champion-social-palier2-19c.json`](../genomes/champion-social-palier2-19c.json) ! *(Confirmé indépendamment sur **3 lignées** de `foret_n1` après correction du bug d'indexation `base_culture` dans `crates/genofauna-lab/src/playback.rs` : `#1394532 = 2 348 IG` (`CIC 0,783 b`, `diff 85,4 pts`, `dir B = −0,393`, `P2 soc 0,67`, `Δd +4,99 u`, empreinte `226e316b38e2f951` — et `2 345 IG` sur `etape19d-unification-p1234.toml`), `#1396279 = 2 231 IG` (`CIC 0,769 b`, `dir B = −0,089`, `Δd +2,39 u`), `#1394367 = 2 187 IG` (`CIC 1,013 b`, `diff 100,0 pts`, `relais 0,975`, `Δd +1,86 u`). Ancien record : `1 439 IG` sur `champion-palier1-14e.json`.)*
- **Run d'unification `unif19d-20261228` (`450,7` h-îlots GCP Spot, `5/5` énergie exacte `OK`, `0` préemption, `0` refusé)** : **`45,7 %`** de recombinaison `[1234]` en POET, **nouveau record absolu d'ablation plasticité `+194,5 s`** (`poet/savane_n0 #1290664`, `×2,9` l'ancien record `+67,1 s`), `P3 = 0,62 (50 %)` et `P4 = 0,83 (100 % duo)` dans des génomes `[1234]`. En revanche, `seuil_speciation = 3,50` a provoqué une panmixie diluant `P1`/`P2` vers la survie pure (`500,5 s`, `×5,15`) à `t = 26 h` → la suite `19e` resserrera `seuil_speciation` (`1,8–2,2`) avec spécialisation écologique par îlot et amorçage direct `P1+P2`.

### Commande de reproduction du record cumulatif `2 348 IG`
```bash
cargo run --release -p genofauna-lab -- score --config config/etape19-chasse-palier2.toml --genome genomes/champion-social-palier2-19c.json --graines-fuite 10
```
