# Rapport de session autonome — 1er janvier 2027

Session autonome exécutée à **`0 €`** (calcul local sur CPU, aucune modification de `crates/`, aucun `git push`).

---

## 1. Synthèse des 5 volets

| Volet | Résultat principal | Vérification |
|---|---|---|
| **Unity `19bis-b / b+ / c`** | Commit local `9024473` — terrain Planète 96 sans couture, flore `38` archétypes (`19` essences), marche anti-glissement 22 os | `target/unity-editmode-19bis.xml` : **`56 / 56 PASSED`** (`58,16 s`, `0` erreur CS/Shader) |
| **Grille citoyenne (`contribuer`)** | `12 / 12` sessions sur parcelle `#1/96 · savane` (`https://grid.genofauna.com`, `emmanuel-pc-20008`), `8 113,97 s` (`2,25 h` réelles) | `0` refusé, `12 / 12` énergie exacte `OK`, `3` entrées Hall of Fame vérifiées (`571`, `626`, `532 IG`), record mondial `4 407 IG` intact |
| **POET V2 (`poet-p4-push`)** | `8` niches × `36` itérations (`3 924,25 s`), `meilleure niche : poet_it27_n34` (`0,681`), `comp max 866,4`, `11` env. admis / `33`, `142 / 2` transferts | Énergie exacte `OK` ; **`2` nouveaux champions `4/4`** archivés (`4 388 IG` **record de compacité `137` câbles**, `4 350 IG`) |
| **Archipel `archipel-p4-wave2`** | `20,00 h` simulées (`4 193,75 s`), `11 871` migrations, empreinte `ed77dd481cf335b0` | Énergie exacte `OK` ; **`1` nouveau champion `4/4` phare** archivé (`4 399 IG`, `P2 1,00`, `P3 1,00`, `survie ×3,34`) |
| **Biodiversité `bestiaire-v2`** | `30,00 h` simulées (`10 855,60 s`), `18 013` migrations, empreinte `67f3ba2fa5756b72` | Énergie exacte `OK` ; **`4` spécialistes V2 évolués** archivés & validés en *smoke test* `600 s` (`144 → 863` créatures, `×6,0`) |

---

## 2. Unity `19bis` (déjà commité en local : `9024473`)

- **Raccord Planète 96 (`19bis-b`)** : interpolation bilinéaire lissée inter-faces (`CartePlanete96.cs`), résolution alignée `48×48` sur la face active avec couture vers les faces voisines (`16×16`) et triplanaire sans voile gris (`RenduTerrain3D.cs`).
- **Flore `38` archétypes (`19bis-b+`)** : `19` essences d'arbres, granulation naturalisée, rehausse crépuscule/nuit (`GenofaunaFlorePBR.shader`), découpage `2×2` GPU Instancing (`RenduFloreInstanciee3D.cs`). Correctif `Gran_Nenuphar` (`hauteurVentRef` `0,8 → 1,2`) appliqué avant le passage `56 / 56`.
- **Faune 22 os anti-glissement (`19bis-c`)** : cycle de pas asymétrique couplé au déplacement réel au sol (`SqueletteCreature3D.cs`, `GenerateurMaillageOrganique3D.cs`, `AnimateurFaune3D.cs`) et animation GPU sur les `4` passes (`GenofaunaFaunePBR.shader`).
- **Propreté** : le diff incident de batchmode sur `unity/GenofaunaViewer/ProjectSettings/QualitySettings.asset` a été restauré (`git checkout --`).

---

## 3. Grille citoyenne en direct (`Emmanuel-PC` / `emmanuel-pc-20008`)

- **Exécution** : `12 / 12` sessions (`8 113,97 s`, soit **`2,25 h`** réelles), `0` refusé, `12 / 12` énergie exacte `1 440 000,0 / 1 440 000,0`.
- **Échanges** : session 1 `envoyés=44, reçus=12`, sessions 2–12 `envoyés=48, reçus=0` (`572` migrants envoyés, `12` reçus, `0` refusé).
- **Hall of Fame vérifié côté relais** : `571 IG`, `626 IG`, `532 IG` (Palier 0 — run non ensemencé sur parcelle fraîche).
- **Télémétrie finale affichée par `contribuer`** : `Record : 4407 IG (Palier 4 — Coopération à rôles différenciés) · 1/96 parcelles actives · 23.6 h cumulées`.
- **Contrôle P4** : `120` candidats extraits (`target/runs-20270101/grille-cands`, gitignoré) ; aucun hit Palier 4 (attendu pour un run non ensemencé de `23,6 h`).
- *Note technique* : en fin de session, la relecture directe HTTPS de `/sante` via Python `urllib` a retourné `CERTIFICATE_VERIFY_FAILED (certificate has expired)` ; les chiffres ci-dessus proviennent directement du journal `contribuer`.

---

## 4. Nouveaux champions `4/4` archivés dans `genomes/` (validés `10 / 10` graines OOD)

Évalués sur le même binaire avec `config/etape19f-unification-p4.toml`. Les doublons SHA1 avec des champions `19q`/`19r` existants (`r_009`, `r_054`, `w_077`) ont été écartés.

| Fichier archivé | Origine | Câbles / Cachés | Score `10g` | Survie | `P1b` (CIC / relais) | `P2` (Δd) | `P3` (cass.) | `P4` `10g` (`frac.`) | `P4` `4g` (dépl. lourd / énergie) |
|---|---|---:|---:|---:|---|---|---|---|---|
| [champion-palier4-allround-202701.json](file:///c:/Devs/Genofauna/genomes/champion-palier4-allround-202701.json) | `archipel-p4-wave2` (`w_006_aride_33970`) | `155 / 28` | **`4 399 IG`** | **`312,6 s` (`×3,34`)**, `5,0 %` tuées | `0,990 b` / **`0,967`** (`diff 69,7 pts`) | **`1,00`** (`+9,64 u`) | **`1,00`** (`100 %`) | `0,78` (`90 %`) | `84,1 / 100` (`100 %`, `0,51 u`, `154,8 vs 0,0 u`) |
| [champion-palier4-compact-202701.json](file:///c:/Devs/Genofauna/genomes/champion-palier4-compact-202701.json) | `poet-p4-push` (`r_017_foret_n1_9426`) | **`137 / 24`** | `4 388 IG` | `220,0 s` (`×2,35`), `1,5 %` tuées | **`0,995 b`** / `0,588` (`diff 66,5 pts`) | `0,64` (`+1,80 u`) | `0,64` (`50 %`) | **`0,82`** (**`100 %`**) | `82,7 / 100` (`100 %`, `0,33 u`, `160,0 vs 0,0 u`) |
| [champion-palier4-poet-202701.json](file:///c:/Devs/Genofauna/genomes/champion-palier4-poet-202701.json) | `poet-p4-push` (`r_049_poet_it15_n22_129006`) | `180 / 32` | `4 350 IG` | `249,6 s` (`×2,67`), `2,0 %` tuées | `0,431 b` / `0,460` (`diff 51,0 pts`) | `0,81` (`+2,84 u`) | `0,87` (`70 %`) | `0,70` (`80 %`) | `80,2 / 100` (`100 %`, `0,03 u`, `158,7 vs 0,0 u`) |

Points notables :
- **`champion-palier4-compact-202701.json`** (`sha1=10fe5f300cde`) établit un **nouveau record de compacité `4/4`** avec **`137` câbles / `24` cachés** (contre `138` précédemment sur `champion-palier4-19p.json` et `champion-palier4-poet-19r.json`), tout en conservant `100 %` duo sur `10` graines OOD.
- **`champion-palier4-allround-202701.json`** (`sha1=b9a852ea2fee`) devient le **meilleur profil équilibré `4/4`** (`4 399 IG`, `P2 = 100 %`, `P3 = 100 %`, `CIC 0,990 b`, `relais 0,967`, survie `×3,34` et fort déplacement lourd `0,51 u` en `4g`).
- **`poet-p4-rest-results.txt`** : `191` génomes balayés, **`23` hits** (`18 VALIDÉ ✓` en `4g`) ; **`wave2-p4-results.txt`** : `33` génomes balayés, **`20 VALIDÉ ✓` en `4g`**.

---

## 5. Biodiversité `bestiaire-v2` (`30,00 h` simulées)

Population finale à `t = 108 001 s` (`30,00 h`, `18 013` migrations, empreinte `67f3ba2fa5756b72`, énergie exacte `OK`) :

| Biome | Total (`n`) | Herbivores (`< 0,25`) | Omnivores (`0,25–0,65`) | Carnivores (`≥ 0,65`) | Nageurs (`aq ≥ 0,5`) | Voleurs (`vol ≥ 0,5`) | `max_gen` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `savane` | `170` | `138` | `9` | `23` | `43` | `40` | `3 161` |
| `foret` | `233` | `214` | `4` | `15` | `28` | `18` | `3 160` |
| `polaire` | `131` | `98` | `24` | `9` | `9` | `10` | `3 159` |
| `aride` | `141` | `104` | `29` | `8` | `8` | `90` | `3 159` |

### Constat scientifique honnête sur les carnivores
Sur les `95` carnivores (`regime ≥ 0,65`) présents dans les populations et archives finales :
- **`0` carnivore terrestre** (`aq < 0,5`).
- **`100 %` descendent du fondateur aquatique `19`** (`requin-9a`), avec seulement **`1–5` câbles et `0` neurone caché** (y compris `aride arch id=5042705`, `gen=2171`, `desc=47`, `cab=2`, `hid=0`, `reg=1,00`, `aq=1,00`).
- En conséquence, **aucun nouveau « carnivore CTRNN évolué » n'a été archivé**. À l'inverse, les omnivores, nageurs et voleurs ont véritablement développé des cerveaux CTRNN profonds (`59–162` câbles, `5–26` cachés) sur `1 044–3 154` générations.

### Spécialistes V2 évolués archivés dans `genomes/`

| Fichier archivé | Origine | `gen` / `desc` | Câbles / Cachés | `regime` / `aq` / `vol` / `machoire` |
|---|---|---|---|---|
| [omnivore-v2-202701.json](file:///c:/Devs/Genofauna/genomes/omnivore-v2-202701.json) | `polaire arch #3272179` (`fond=3183713`) | `1 482 / 47` | `75 / 9` | `0,350 / 0,095 / 0,309 / 0,728` |
| [omnivore-volant-v2-202701.json](file:///c:/Devs/Genofauna/genomes/omnivore-volant-v2-202701.json) | `savane arch #9461322` (`fond=469687`) | `2 712 / 35` | `120 / 18` | `0,343 / 0,063 / 0,725 / 0,887` |
| [nageur-v2-202701.json](file:///c:/Devs/Genofauna/genomes/nageur-v2-202701.json) | `foret pop #8601413` (`fond=6596430`) | `3 154 / 24` | `162 / 26` | `0,010 / 0,773 / 0,136 / None` |
| [oiseau-v2-202701.json](file:///c:/Devs/Genofauna/genomes/oiseau-v2-202701.json) | `aride arch #2379022` (`fond=1819980`) | `1 044 / 38` | `117 / 16` | `0,000 / 0,022 / 0,833 / None` |

### *Smoke test* de viabilité (`600 s`, `config/etape19f-unification-p4.toml`)
Lancé avec `36` fondateurs/biome (`8`×4 spécialistes ci-dessus + `4`×`requin-v2` `cab=2` comme prédateur) :
- Terminé en **`25,64 s`**, empreinte `022a79e9f397d399`, **`100` migrations**, énergie exacte **`1 440 000,0 / 1 440 000,0 OK`**.
- Croissance globale **`144 → 863` créatures (`×6,0`)** avec maintien simultané de toutes les niches dans chaque biome :
  - `aride` : `240` (`H=174, O=56, C=10`, `Swim=30, Fly=139`)
  - `foret` : `266` (`H=243, O=4, C=19`, `Swim=46, Fly=41`)
  - `polaire` : `107` (`H=92, O=5, C=10`, `Swim=13, Fly=90`)
  - `savane` : `250` (`H=163, O=61, C=26`, `Swim=49, Fly=108`)

---

## 6. Pistes recommandées pour la suite

1. **Co-évolution prédateurs terrestres** : lancer un run ciblé avec *niche protection* ou co-évolution dédiée aux carnivores `regime ≥ 0,65, aq < 0,5`, car la lignée requin `cab=2` domine actuellement toute la niche carnivore par son faible coût énergétique.
2. **Test visuel Unity des nouveaux spécialistes** : charger les `4` génomes `*-v2-202701.json` + `champion-palier4-allround-202701.json` dans le *viewer* `19bis` pour vérifier les allures (marche, nage, vol) et l'absence de régression sur les raccords Planète 96.
3. **Renouveler/vérifier le certificat HTTPS** de `https://grid.genofauna.com` (alerte `certificate has expired` vue côté Python `urllib` en fin de session).
