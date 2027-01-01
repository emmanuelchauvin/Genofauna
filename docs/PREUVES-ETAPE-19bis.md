# Preuves — Étape 19bis (Refonte graphique naturaliste & faune squelettique adaptative)

**Date :** 1er janvier 2027  
**Moteur :** Unity 6.7 LTS (`6000.7.0f1`) + URP `17.7.0`  
**Invariant respecté :** **0 modification dans `crates/`** (`git diff --stat crates/` vide — règles de simulation, déterminisme, conservation énergétique `Energie(i64)` et scores `IG` strictement intacts).

---

## 1. Résumé des sous-lots validés (`19bis-a` → `19bis-c`)

### `19bis-a` — Pipeline URP naturaliste, éclairage, ombres, ciel & eau physique *(commité `757f0b3`)*
- `Renderer3D.asset` (Forward + SSAO *BlueNoise*) promu à l'index `0` dans `UniversalRP.asset` (`Renderer2D` conservé à l'index `1`).
- Textures de profondeur/opaque activées, ombres douces cascadées (`3` cascades), `DirectionalLight` Soleil/Lune pilotée par `PhaseJour` et `Volume` HDR global (*ACES Tonemapping*, *Bloom*, *Color Grading*, *Vignette*), câblés sur les 4 préréglages de `ReglagesGraphiques3D.cs`.
- `Genofauna3D.shader` (4 passes URP : `UniversalForward`, `ShadowCaster`, `DepthOnly`, `DepthNormals`).
- `GenofaunaEau3D.shader` (absorption Beer-Lambert par profondeur réelle, réfraction sécurisée, écume de rivage, Fresnel).
- `GenofaunaEtoiles3D.shader` (atmosphère Rayleigh/Mie jour/aube/crépuscule/nuit).
- Confinement strict de la végétation aquatique sous la surface de l'eau.

### `19bis-b` & `19bis-b+` — Terrain naturaliste, flore botanique CC0 GPU Instancing & continuité Planète 96
- `GenerateurTexturesTerrain.cs` : palettes naturalistes `1024×1024` sans fissures noires (herbe olive/humus `3,4`, sable galets/limon `3,0`, roche stratifiée `4,2` plancher relevé `0,40 → 0,68`, neige douce `2,2`).
- `Genofauna3D.shader` : GPU Instancing sur les 4 passes (`#pragma multi_compile_instancing` + `_CouleurInstance`), transitions triplanaires organiques `Fbm3` double échelle, berge humide via `1 - color.a`, vent ancré à la racine pour `matId ∈ (0,42 ; 0,48)`.
- **Continuité Planète 96 sans couture (`CartePlanete96.cs` + `RenduTerrain3D.cs`)** :
  - Interpolation bilinéaire lissée (`SmoothStep01`) entre les 4 centres de parcelles voisins (y compris à travers les arêtes du cube via `BiomeCellule` / `DirectionVersCube`).
  - Raccord altimétrique exact `PoidsBordDomaineActif` échantillonnant le vrai bord des terrains Rust actifs (`terrainsActifs96`, `HauteurBordActif = 1,80`).
  - Résolution alignée (`48×48` sur la face `0` pour supprimer tout *T-junction*, couture linéaire vers `16×16` sur le bord externe), triplanaire complet sans voile gris au contact des îlots actifs, palettes/marbrures alignées sur `CouleurTerrain`.
  - Remplacement du cadre carré turquoise par `DemarcationOrbite96` (haute orbite `> 150 u`) et `SurbrillanceParcelle96` drapée au survol/sélection.
- **Flore botanique PBR *alpha-cutout* CC0 (`Assets/Resources/Flore/`, `2,27 Mo`, [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md))** :
  - `11` textures Poly Haven CC0 (`bark_brown_02`, `jacaranda_tree`, `fir_tree_01`, `fern_02`, `grass_medium_01`).
  - `GenofaunaFlorePBR.shader` : 4 passes URP instanciées avec `clip(alpha - _Cutoff)` sur les 4 passes (vraies ombres découpées), normales `nor_gl` sans tangentes précalculées, vent ancré racine via `color.a`, SSS chlorophylle, plancher ambiant crépuscule/nuit relevé (`1,15 → 1,42`) et léger *rim* ciel/lune.
  - `GenerateurMaillagesFlore3D.cs` : **`38` archétypes de décors** (`19` essences d'arbres : chênes, acacias, sapins, sapin enneigé, palmiers, **baobab, arbre dragonnier, bouleau, érable d'automne, saule pleureur, cyprès, pin tordu, banyan exotique, fougère géante, yucca** + cactus, cactus cierge, buisson fleuri, fougères, roseaux, herbes, rochers, banquise/icebergs), teinte d'écorce par essence, maillages `LOD0`/`LOD1`, et granules forestières naturalisées.
  - `RenduFloreInstanciee3D.cs` : `Graphics.DrawMeshInstanced` en cellules `2×2` (lots `<= 1023`, frustum/horizon culling).
  - Correctif validé par test : `Gran_Nenuphar` recalé (`hauteurVentRef = 1,2f`) pour rester ancré sur l'eau (`uv.x <= 0,05`).

### `19bis-c` — Refonte faune : xénofaune squelettique 22 os, IK anti-glissement & shader PBR animal
- Sous-système dédié `unity/GenofaunaViewer/Assets/Scripts/Planete3D/Faune/` :
  - `MorphologieCreature3D.cs` : 7 archétypes locomoteurs dérivés exclusivement de `GfCreature` (`Rampant`, `Bipede`, `Quadrupede`, `ExotiquePrehensile`, `Hexapode`, `Nageur`, `Volant`) ; transforme les lignées non segmentées à `4` paires de pattes en xénofaune crédible (`4` pattes porteuses sous le corps + `2` bras préhensiles) plutôt qu'en colonies d'araignées.
  - `GenerateurMaillageOrganique3D.cs` : maillages continus loftés à `22` os (`BoneWeight` normalisés, cache par `SignatureMorphologique3D`), 3 LODs, appariement exact des longueurs cuisse/tibia/pied de repos (`PosPiedsBind`, `LongCuisseBind`, `LongTibiaBind`), encodage `uv3` (`TEXCOORD2`) pour l'animation des pattes GPU sur `LOD1`/`LOD2`.
  - `SqueletteCreature3D.cs` : cycle de pas asymétrique anti-glissement `CalculerCyclePas` (`DutyStance = 0,56`, appui arrière linéaire `+1 → -1` à `lift = 0`, vol avant lissé `-1 → +1` à levée sinusoïdale), IK analytique 2-os avec axe de repos exact du tibia, allures différenciées (bipède, marche 4 temps → trot diagonal, tripode alterné hexapode, pattes repliées en vol), transfert latéral/roulis/stabilisation de la tête.
  - `AnimateurFaune3D.cs` : pool fixe `LOD0` (`8/18/32/44` rigs + `1` rig Vitrine Studio 3D), seuils relevés (`45/68/92/120 u`), phase couplée au déplacement réel au sol (`dtSim` exact transmis depuis `PlaneteTempsReel3D`), lots GPU Instancing `LOD1`/`LOD2`.
  - `GenofaunaFaunePBR.shader` : 4 passes URP instanciables, contre-illumination, motifs génétiques, micro-relief peau/pelage/écailles/chitine/plumes, cornée brillante + *tapetum lucidum* nocturne, animation vertex-shader des pattes sur les **4 passes**.

---

## 2. Résultats de validation

| Suite | Commande / Mode | Résultat | Détails |
| --- | --- | --- | --- |
| **Unity 6.7 EditMode** | `-batchmode -nographics -runTests -testPlatform EditMode` | **`56 / 56` passés (`0` échec, `0` ignoré)** | `target/unity-editmode-19bis.xml` · **`0` `error CS`**, **`0` `Shader error`** |
| **Rust `crates/` diff** | `git diff --stat crates/` | **Vide (`0` fichier modifié)** | Cœur de simulation strictement intact |
| **Rust `fmt` / `clippy` / `test`** | `cargo fmt --all --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace` | **`451` passés (`0` échec, `10` ignorés)** | `331` core + `11` ffi + `109` lab |

*Note :* le premier lancement EditMode a donné `55/56` (seul `Gran_Nenuphar` dépassait de `0,006` le seuil d'ancrage au vent `0,05` : `0,05625`). Après ajustement (`hauteurVentRef = 1,2f`), le relancement complet a validé **`56/56` (`Unity exit code: 0`)**.

---

## 3. Reste pour `19bis-d` (clôture finale & Release `v0.19.1`)
- Relever une mesure FPS stabilisée en standalone build (`≥ 60 FPS` en qualité `Élevé` sur `Planète 96`).
- Reconstruire `Genofauna-Windows-x64.zip` (embarquant la refonte `19bis` + l'UI `Planète 96` épurée + `omnivore-v2-19q.json`) et publier la Release `v0.19.1`.
