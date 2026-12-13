# Preuves — Étape 8a : Temps réel interactif 2D (Unity 6.7 LTS)

Date : 13 décembre 2026
Machine de référence : Intel Core Ultra 7 155H (16 cœurs / 22 fils), Windows, Unity **6.7 LTS (`6000.7.0f1`)**, DLL `genofauna_ffi.dll` compilée en `--release` avec `RUSTFLAGS="-C target-cpu=native"`.
Spécification : [`docs/Etape-8a.md`](Etape-8a.md)

---

## 1. Vérifications techniques et tests automatisés

### Côté Rust (`genofauna-core`, `genofauna-ffi`, `genofauna-lab`)
```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
- **0 avertissement clippy**, **269/269 tests verts** :
  - `genofauna-core` : **210 passed** (dont `avancer_pas_par_pas_donne_exactement_la_meme_empreinte_que_par_tranches` prouvant la stricte identité bit à bit entre pas temps réel et tranches `archipel`, et `transferer_creature_conserve_exactement_l_energie_du_continent`).
  - `genofauna-ffi` : **6 passed** (dont `archipel_ffi_cycle_complet_avance_inspecte_transfere_et_exporte` exerçant création TOML, avancement parallèle `rayon`, stats, obstacles, liens, créatures, détail JSON, export/import bestiaire et transfert inter-îlots à énergie globale exacte).
  - `genofauna-lab` : **53 passed**.
- En-tête C régénéré automatiquement par `cbindgen` dans [`crates/genofauna-ffi/include/genofauna.h`](../crates/genofauna-ffi/include/genofauna.h).
- DLL native compilée et copiée dans `unity/GenofaunaViewer/Assets/Plugins/genofauna_ffi.dll` via [`scripts/build-unity-plugin.ps1`](../scripts/build-unity-plugin.ps1).

### Côté Unity 6.7 LTS (`unity/GenofaunaViewer`)
- Génération en mode batch sans erreur de `Assets/Scenes/Continent.unity` (placée en tête du build) via [`CreerSceneContinent.cs`](../unity/GenofaunaViewer/Assets/Editor/CreerSceneContinent.cs).
- Tests EditMode exécutés sous `Unity 6000.7.0f1` : **23/23 tests verts (`0` échec)**, incluant [`TestsContinent.cs`](../unity/GenofaunaViewer/Assets/Tests/EditMode/TestsContinent.cs) (`ArchipelNatifCycleCompletEtConservationEnergie`) qui appelle la vraie DLL Rust `genofauna_ffi.dll` depuis C# et valide l'alignement octet par octet des structures FFI et la conservation d'énergie exacte (`1 080 000,0`).

---

## 2. Validation interactive en direct dans Unity 6.7 LTS

Scène [`Assets/Scenes/Continent.unity`](../unity/GenofaunaViewer/Assets/Scenes/Continent.unity) validée en mode **Play** en direct avec les **champions CTRNN de 40 h** (`target/plan-a-vague1-7b-40h`) :

- **Performances temps réel :** **120 à 209 FPS** avec **~1 500 à 1 672 créatures vivantes** simulées en parallèle sur les 4 biomes (`savane`, `foret` à 4 fourrés, `polaire` avec bande froide, `aride`), conservation d'énergie affichée exacte (`1080000/1080000`).
- **Carte interactive `2 × 2` :** étiquettes de biomes, halos de saisons tournantes (strictement contenus dans chaque îlot), bords ouverts et **ponts cycliques** s'allumant en cyan à l'ouverture (`savane ↔ polaire` et `polaire ↔ aride`), navigation fluide (`0` vue continent, `1`–`4` zoom par îlot, clic droit + molette + `F`).
- **Vie intérieure et cerveau CTRNN observables en direct :**
  - comportement émergent vérifié visuellement (ex. carnivore `#315` à `17` descendants calé sur `Effort : 0,49` juste sous le `seuil 0,50` avec `Fatigue : 0 %`, halos violets de peur s'allumant sur les proies à l'approche) ;
  - schéma cérébral temps réel montrant entrées visuelles/internes, neurones cachés CTRNN multi-échelles (`0,05 s → 114 s`) pulsant en bleu/or selon `h(t)` et boucles récurrentes.
- **Exploration & boucle propriétaire validées :**
  - **Top 10 Champions (`T`)** avec recherche directe par `#ID`, filtres combinables (`Tous/Sav/For/Pol/Ari`, `Tous/Herb./Carn./Mig./Mém.`), 6 critères (`Desc.`, `Âge`, `Taille`, `Gén.`, `Cerveau`, `Énergie`), mode `Figer` et focus/suivi caméra en un clic ;
  - **Transfert manuel inter-îlots** vérifié en direct (`Transféré de foret vers savane (#6539, énergie conservée)`) et **export / import bestiaire** autonome au format `CreatureExportee` JSON v1 dans `bestiaire/`.

---

## 3. Enseignement clé pour l'étape 8b

L'observation directe dans Unity a immédiatement révélé un constat précieux pour l'étape suivante : les îlots `150 × 150` (~450 créatures) étaient parfaits pour accélérer l'évolution en ligne de commande, mais donnent un effet « boîte de Petri » trop dense à l'écran. L'étape 8b ouvrira de **grands espaces naturels (`400 × 400`+)** avec relief (montagnes/cols, lacs/rivières/gués), cycle jour/nuit, saisons asymétriques et écologie enrichie — consignés dans [`docs/Etape-8b.md`](Etape-8b.md) et [`docs/ROADMAP.md`](ROADMAP.md).
