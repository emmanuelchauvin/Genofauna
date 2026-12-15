# Preuves — Étape 9 (Faune aérienne 9a & Planète *Cubed Sphere* 9b)

Toutes les mesures ci-dessous proviennent directement du cœur déterministe `genofauna-core`, de `genofauna-lab` et de la suite Unity 6.7 LTS EditMode.

## 1. Suite de tests automatisés

- **Rust (`cargo test --workspace`) :** **294 / 294 tests verts**, `cargo clippy --workspace --all-targets -- -D warnings` = **0 warning**, `cargo fmt --all` propre.
  - Empreintes historiques `1–8b.3c` strictement inchangées (toutes les nouvelles règles sont conditionnées à `vol.actif == true`).
  - Nouveaux tests cœur :
    - `vol::tests::*` (portance, altitude de croisière, coût carapace/vol, validation),
    - `monde::tests::oiseau_vole_au_dessus_des_obstacles_et_echappe_au_predateur_au_sol`,
    - `monde::tests::oiseau_se_fatigue_en_vol_et_doit_se_poser_pour_se_reposer`,
    - `monde::tests::oiseau_ne_peut_pas_brouter_les_algues_immergees`,
    - `archipel::tests::planete_cubed_sphere_6_faces_conserve_energie_et_est_deterministe` (6 faces, 24 liens dirigés, rotations/inversions aux pôles, conservation exacte de l'énergie, déterminisme bit à bit).
- **Unity 6.7 LTS EditMode :** **31 / 31 tests verts** (`~1,58 s`), dont :
  - `ArchipelNatif9aOiseauxEtVol3D`,
  - `ArchipelNatif9bPlanete6FacesSphere` (6 îlots, 5 lignées Terre+Eau+Air, conservation exacte `1 320 000`),
  - `CartePlanete96TopologieEtParcellesVerrouillees` (96 parcelles, 4 actives + 92 verrouillées, 8 frontalières),
  - `GenerateurTexturesTerrainProduitPackPbr512Complet` (8 textures PBR `512 × 512` albedo + normal maps).

## 2. Run 9a — Validation 4 h simulées (continent `2 × 2` + vol 3D)

- **Commande :** `genofauna-lab archipel --config config/archipel-2x2-9a-oiseaux.toml --duree 14400 --sortie target/evolution-9a-4h`
- **Durée réelle :** `8 min 15 s` (~`29×` temps réel)
- **Empreinte archipel :** `001f1f851a83ab9e`
- **Conservation d'énergie :** `1 080 000,0 / 1 080 000,0` (exacte au millième)
- **Résultats observés :**
  - Émergence spontanée d'**oiseaux (`vol = 1,00`, Gén. 166)** dans les 4 biomes à partir d'ancêtres 100 % au sol (`vol = 0`).
  - Émergence spontanée de **64 prédateurs aquatiques purs (« requins », `aquatique = 0,97`, Gén. 109)** dans le lac de savane.
  - Extraction des 5 lignées championnes authentiques dans `genomes/` : `herbivore-champion-8b3c.json`, `meute-carnivore-8b3c.json`, `poisson-champion-8b3c.json`, `requin-champion-9a.json`, `oiseau-champion-9a.json`.

## 3. Runs 9b — Planète *Cubed Sphere* 6 faces & diagnostic écologique

### Run nocturne exploratoire (`161 h` simulées, interrompu volontairement)
- **Constat 1 :** avec 4 bords ouverts à `2 migrants / 60 s` (`480` migrations/h/face), `460 953` migrations ont homogénéisé la planète (`ext = 100 %` sur 5 faces).
- **Constat 2 :** dès la coupure de l'amorçage (`t = 8 h`), extinction des carnivores en 1 h (`86 → 0`), montrant la surpuissance du vol sans fatigue.

### Run de validation 12 h après calmage migratoire ×10 (`target/evolution-9b-12h`)
- **Durée réelle :** `30 min 58 s` (`23,2×` temps réel sur 6 faces parallèles `rayon`)
- **Empreinte archipel :** `e06289ebe52e8f3a`
- **Conservation d'énergie :** `1 320 000,0 / 1 320 000,0` (exacte au millième)
- **Migrations cumulées :** `3 475` (calmé ×10) → **92–99 % de faune native** préservée sur `savane`, `ocean`, `aride` et `antarctique`.
- **Spéciation géographique mesurée (Gén. `512–529`) :**
  - `ocean` a évolué vers `aq = 0,63` (oiseaux marins) vs `arctique` `aq = 0,15`.
  - Divergence des deux pôles isolés : `antarctique` (`vol = 0,69`) vs `arctique` (`vol = 0,52`).
  - Fixation générale de la plasticité associative DeltaNet (`88–96 %`) et vision crépusculaire/nocturne (`45–59 %`).
- **Diagnostic final & correctifs (commit `9e6c7bf`) :** les oiseaux (`99,6 %`) broutaient encore les algues immergées et ne se fatiguaient pas en vol, privant les poissons de leur niche et les carnivores terrestres de proies après `t = 8 h`. Les 2 règles biologiques naturelles (**niche aquatique protégée** + **endurance de vol avec repos au sol**) ont été codées et validées par tests unitaires (`294/294` Rust, `31/31` Unity EditMode).

## 4. Clôture de l'Étape 9

- **9a ✅ + 9b ✅ validées** (`294/294` tests Rust, `31/31` tests Unity 6.7 EditMode, 0 warning clippy, rendu PBR + ciel dynamique jour/nuit + Planète 96 îlots opérationnels).
- **9c (échanges asynchrones réseau) :** reporté à l'**Étape 11** (jeu distribuable & site Web communautaire) afin d'enchaîner directement sur l'**Étape 10** (évolution profonde, complexité des organismes et intelligence croissante).

