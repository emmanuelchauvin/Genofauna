# Preuves de validation — Étape 16 (Grande refonte 3D, UI Toolkit, Grille Live & Distribution 1-clic)

Date : 24 décembre 2026  
Référence : [`docs/Etape-16.md`](Etape-16.md) · [`docs/ROADMAP.md`](ROADMAP.md)

---

## 1. Qualité logicielle & tests automatisés (Rust + Unity 6.7 LTS)

| Suite de validation | Commande | Résultat |
|---|---|---|
| Formatage Rust | `cargo fmt --all` | ✅ `0` écart |
| Linter strict Rust | `cargo clippy --workspace --all-targets -- -D warnings` | ✅ `0` warning, `0` erreur |
| Tests unitaires & intégration Rust | `cargo test --workspace` | ✅ **`373 / 373` passés** (`285` `genofauna-core`, `9` `genofauna-ffi`, `79` `genofauna-lab`) |
| Tests Unity 6.7 LTS EditMode | `Unity.exe -batchmode -nographics -runTests -testPlatform EditMode` (`6000.7.0f1`) | ✅ **`39 / 39` passés**, `0` échec (`target/unity-tests-etape16.xml`) |
| Audit migration hors IMGUI | Recherche `void OnGUI` dans `Assets/Scripts/Planete3D/*.cs` | ✅ **`0` occurrence** (`Planete3D` 100 % UI Toolkit) |

### Nouveaux tests d'intégration validés à l'Étape 16
- **Rust FFI (`archipel_ffi_charge_champion_palier1_14e_stereo`)** : vérifie l'exposition JSON `culture_actif`, `audition_stereo`, `hebb_actif`, la lecture FFI de la grille dynamique du sol vivant `gf_archipel_sol_vivant_ilot` (toutes valeurs dans `[0,15 ; 1,60]`) et l'injection directe d'un génome brut du Hall of Fame via `gf_archipel_importer_genome_json` avec **conservation exacte de l'énergie (`Energie(i64)`)**.
- **Rust Relais (`relais_repond_aux_preflights_cors_options`)** : vérifie le préflight CORS `OPTIONS /api/tableau-de-bord` → `204 No Content` + `Access-Control-Allow-Origin: *` + `Access-Control-Allow-Methods: GET, POST, OPTIONS`.
- **Unity EditMode (`ArchipelNatif16StereoHebbSolEtImportGenomeBrut`)** : valide le marshaling octet-pour-octet C# ↔ Rust des structures étendues `GfCreature`, `GfStatIlot`, `DetailCreature`, `LireSolVivant` et `ImporterGenomeJson` sur `config/etape14e-stereo.toml` + `genomes/champion-palier1-14e.json` (énergie exacte conservée).
- **Unity EditMode (`Etape16ClientGrilleParseEtReglagesGraphiques`)** : valide le parsing JSON de `GET /api/tableau-de-bord`, l'instantané de référence hors-ligne Palier 1 (`1 439 IG`, `96` parcelles), la normalisation d'URL relais, l'échelonnage LOD `Bas → Ultra` de `ReglagesGraphiques3D`, le formatage de `InspecteurCerveauVE` et la présence de l'actif `Resources/UI/GenofaunaPanelSettings` lié à son `ThemeStyleSheet` SDF (`GenofaunaTheme.tss`).

---

## 2. Vérification live du relais CORS & du portail Web vitrine (`web/`)

Test exécuté directement avec le binaire release embarqué dans le paquet distribuable (`target/dist/Genofauna-Windows/genofauna-lab.exe grille-relais --ecoute 127.0.0.1:17878`) :

- **`OPTIONS /api/tableau-de-bord`** : `HTTP 204 No Content` · `Access-Control-Allow-Origin: *` · `Access-Control-Allow-Methods: GET, POST, OPTIONS` ✅
- **`GET /api/tableau-de-bord`** : `HTTP 200 OK` · `12 967` octets JSON · `Access-Control-Allow-Origin: *` ✅
- **Portail Web communautaire** : [`web/index.html`](../web/index.html), [`web/styles.css`](../web/styles.css), [`web/app.js`](../web/app.js) — 100 % statique (zéro dépendance build), branché sur `GET /api/tableau-de-bord` avec **thermomètre vertical interactif des 10 Paliers (`IG 0 → 10 000+`)**, **mode Clair / Sombre**, **switch FR / EN**, radar 6 axes SVG, grille interactive des `96` parcelles et Hall of Fame téléchargeable.

---

## 3. Build autonome Windows 64-bit & packaging multi-OS 1-clic

Exécution de `scripts/build_windows.ps1` + `scripts/creer_installeur_windows.ps1` (Unity 6.7 LTS `6000.7.0f1`, Rust `1.100.1` release) :

| Livrable | Chemin | Détail vérifié |
|---|---|---|
| Exécutable 3D Windows 64-bit | `target/dist/Genofauna-Windows/Genofauna.exe` | ✅ Compilé sans erreur (`0,58 Mo` lanceur + `UnityPlayer.dll` + `Genofauna_Data`) |
| Worker Grille embarqué | `target/dist/Genofauna-Windows/genofauna-lab.exe` | ✅ `7,42 Mo` release (alimente directement le mode *« Contribuer à la Grille »* dans Unity) |
| DLL native Rust | `unity/GenofaunaViewer/Assets/Plugins/genofauna_ffi.dll` | ✅ Compilée release & incluse dans `Genofauna_Data/Plugins/` |
| Archive distribuable 1-clic | `target/dist/Genofauna-Windows-x64.zip` | ✅ **`43,48 Mo`** (inclut `config/`, `genomes/`, `Creer-Raccourci-Bureau.bat`, `LISEZMOI.txt`) |
| Script installeur Inno Setup | `target/dist/genofauna-setup.iss` | ✅ Généré et prêt à compiler `Genofauna-Setup-x64.exe` dès que `ISCC.exe` est présent |
| Scripts Linux & macOS + CI | [`scripts/build_linux.sh`](../scripts/build_linux.sh), [`scripts/build_macos.sh`](../scripts/build_macos.sh), [`.github/workflows/release-etape16.yml`](../.github/workflows/release-etape16.yml) | ✅ Prêts pour la distribution multi-plateformes |

---

## 4. Récapitulatif des nouveaux modules livrés

- **Cœur & FFI** : [`crates/genofauna-core/src/flore.rs`](../crates/genofauna-core/src/flore.rs), [`crates/genofauna-ffi/src/archipel_ffi.rs`](../crates/genofauna-ffi/src/archipel_ffi.rs), [`crates/genofauna-ffi/include/genofauna.h`](../crates/genofauna-ffi/include/genofauna.h), [`crates/genofauna-lab/src/grille.rs`](../crates/genofauna-lab/src/grille.rs)
- **Client 3D & UI Toolkit** : [`GenofaunaArchipelNative.cs`](../unity/GenofaunaViewer/Assets/Scripts/Continent/GenofaunaArchipelNative.cs), [`ReglagesGraphiques3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/ReglagesGraphiques3D.cs), [`RenduMonde3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/RenduMonde3D.cs), [`ClientGrille3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/ClientGrille3D.cs), [`InspecteurCerveauVE.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/InspecteurCerveauVE.cs), [`JaugeIgEtRadarVE.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/JaugeIgEtRadarVE.cs), [`InterfaceModerne3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/InterfaceModerne3D.cs), [`PlaneteTempsReel3D.cs`](../unity/GenofaunaViewer/Assets/Scripts/Planete3D/PlaneteTempsReel3D.cs)
- **Portail Web & Distribution** : [`web/index.html`](../web/index.html), [`web/styles.css`](../web/styles.css), [`web/app.js`](../web/app.js), [`BuildGenofauna.cs`](../unity/GenofaunaViewer/Assets/Editor/BuildGenofauna.cs), [`scripts/build_windows.ps1`](../scripts/build_windows.ps1), [`scripts/creer_installeur_windows.ps1`](../scripts/creer_installeur_windows.ps1), [`scripts/build_linux.sh`](../scripts/build_linux.sh), [`scripts/build_macos.sh`](../scripts/build_macos.sh)

**Verdict :** **Étape 16 validée intégralement (`16a → 16d`)** — le projet est prêt à lancer l'**Étape 17** (course aux Paliers 2 → 4 : mémoire sociale, outils simples, coopération & SIMD/GPU).
