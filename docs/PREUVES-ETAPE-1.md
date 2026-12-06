# Genofauna — Preuves de réalisation de l'étape 1 (Fondations)

Rapport de vérification destiné à une relecture indépendante. Référence : `docs/Etape-1.md` (§7 « Définition de terminé »).

- Date des vérifications : 6 décembre 2026, entre 15 h 10 et 15 h 15 (heure de Paris), sur le PC de développement (Windows 11).
- Toutes les sorties ci-dessous ont été produites par de nouvelles exécutions au moment de la rédaction, et non recopiées de sessions antérieures. Seule exception, signalée : l'affichage dans Unity (§2.5), prouvé par une capture d'écran.
- Dépôt : https://github.com/emmanuelchauvin/Genofauna (privé), branche `main`, commit `e185fc2`. Le dépôt local est identique au dépôt distant (`## main...origin/main`, aucune modification en attente).

## 1. Synthèse

| # | Critère de « terminé » (Etape-1.md §7) | Statut | Preuve |
| --- | --- | --- | --- |
| 1 | `cargo test`, `cargo clippy` et `cargo fmt --check` passent à la racine | ✅ | §2.1 (local) et §2.6 (CI GitHub) |
| 2 | `genofauna-lab version` affiche la version | ✅ | §2.2 |
| 3 | `genofauna-lab run --config config/monde-defaut.toml --pas 100000` affiche 100000 pas et une vitesse | ✅ | §2.2 |
| 4 | Le script `build-unity-plugin` compile la bibliothèque native et la copie dans Unity | ✅ | §2.3 |
| 5 | La scène Unity `Main` affiche la version et « 100 pas » lus depuis Rust | ✅ (preuve visuelle) | §2.4 et §2.5 |
| 6 | `README.md`, `CLAUDE.md`, `docs/SPEC.md`, `docs/GLOSSAIRE.md`, `docs/DECISIONS.md` existent et sont à jour | ✅ | §3 |

Écarts et limites connus : voir §5. Ils ne remettent pas en cause les critères ci-dessus, mais le relecteur doit les connaître.

## 2. Preuves

### 2.1 Qualité du code (local)

Outils : `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1`, toolchain imposée par `rust-toolchain.toml` (`1.100.1-x86_64-pc-windows-msvc (overridden by 'C:\Devs\Genofauna\rust-toolchain.toml')`).

```
### cargo fmt --all --check
code de sortie : 0
### cargo clippy --workspace --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.29s
code de sortie : 0
### cargo test --workspace
     Running unittests src\lib.rs (genofauna_core)
test config::tests::le_pas_de_temps_par_defaut_vaut_un_trentieme ... ok
test monde::tests::mille_pas_donnent_mille ... ok
test monde::tests::un_monde_neuf_n_a_fait_aucun_pas ... ok
test version::tests::la_version_correspond_au_cargo_toml ... ok
test rng::tests::deriver_est_deterministe ... ok
test rng::tests::meme_graine_meme_suite ... ok
test rng::tests::graines_differentes_suites_differentes ... ok
test rng::tests::identifiants_differents_suites_differentes ... ok
test result: ok. 8 passed; 0 failed
     Running unittests src\lib.rs (genofauna_ffi)
test tests::creer_avancer_detruire ... ok
test tests::la_graine_est_transmise ... ok
test tests::la_version_c_correspond_au_coeur ... ok
test tests::les_pointeurs_nuls_sont_ignores ... ok
test result: ok. 4 passed; 0 failed
     Running unittests src\main.rs (genofauna_lab)
test tests::un_fichier_invalide_donne_une_erreur_claire ... ok
test tests::la_configuration_par_defaut_se_charge ... ok
test tests::un_fichier_absent_donne_une_erreur_claire ... ok
test result: ok. 3 passed; 0 failed
code de sortie : 0
```

Correspondance avec les tests minimum exigés (Etape-1.md §4) :

| Test exigé | Test(s) correspondant(s) |
| --- | --- |
| Même graine, même suite de 1 000 nombres ; graines différentes, suites différentes | `rng::meme_graine_meme_suite`, `rng::graines_differentes_suites_differentes` (+ 2 tests sur les sous-générateurs) |
| La configuration par défaut se charge sans erreur | `genofauna_lab::la_configuration_par_defaut_se_charge` (charge `config/monde-defaut.toml` et vérifie l'égalité avec `ConfigMonde::default()`) |
| `Monde::pas()` × 1 000 donne `nombre_de_pas() == 1000` | `monde::mille_pas_donnent_mille` |
| Les fonctions FFI créent, font avancer et détruisent un monde | `ffi::creer_avancer_detruire` (appelle les fonctions `extern "C"`), plus `les_pointeurs_nuls_sont_ignores` et `la_graine_est_transmise` |

### 2.2 L'atelier `genofauna-lab`

Binaire de release (`target\release\genofauna-lab.exe`) :

```
### genofauna-lab version
genofauna-core 0.1.0
code : 0

### genofauna-lab run --config config/monde-defaut.toml --pas 100000
Pas effectués : 100000
Temps écoulé  : 0.000 s
Vitesse       : 2036659878 pas/s
code : 0

### genofauna-lab run --config absent.toml --pas 10   (cas d'erreur)
Erreur : impossible de lire le fichier de configuration « absent.toml » : Le fichier spécifié est introuvable. (os error 2)
code : 1

### configuration invalide (graine = "abc")
Erreur : le fichier de configuration « …\gf-invalide.toml » est invalide :
TOML parse error at line 1, column 10
  |
1 | graine = "abc"
  |          ^^^^^
invalid type: string "abc", expected u64
code : 1
```

Les messages d'erreur sont en français et le code de sortie vaut 1 en cas d'erreur. Sur la vitesse affichée, voir la limite 5.6.

### 2.3 Bibliothèque native et script `build-unity-plugin`

Symboles exportés par `genofauna_ffi.dll` (`dumpbin /exports`). Ce sont exactement les 5 fonctions exigées par Etape-1.md §3.4 :

```
1    0 00001250 gf_monde_creer
2    1 000013E0 gf_monde_detruire
3    2 00001400 gf_monde_nombre_de_pas
4    3 00001410 gf_monde_pas
5    4 00001420 gf_version
```

Exécution du script `scripts/build-unity-plugin.ps1` (sortie de la session de mise en place, même jour, 14 h 05) :

```
Compilation de genofauna-ffi (release)...
Copié : C:\Devs\Genofauna\target\release\genofauna_ffi.dll -> C:\Devs\Genofauna\unity\GenofaunaViewer\Assets\Plugins
```

Contrôle d'intégrité refait au moment du rapport : la DLL présente dans Unity est identique, octet pour octet, à une recompilation fraîche de `genofauna-ffi` faite comme le fait le script (`cargo build --release -p genofauna-ffi`). Les deux fichiers ont la même empreinte SHA-256 :

```
target\release\genofauna_ffi.dll                          FBCDE1AAF92D88A552E6C36140DFF2F50B98E0DBA93F7333F7FA13E9A93DD85B
unity\GenofaunaViewer\Assets\Plugins\genofauna_ffi.dll    FBCDE1AAF92D88A552E6C36140DFF2F50B98E0DBA93F7333F7FA13E9A93DD85B
```

L'en-tête C `crates/genofauna-ffi/include/genofauna.h` est généré par cbindgen à chaque compilation et versionné. Il déclare `Monde` comme type opaque et documente la propriété de la mémoire pour chaque fonction.

### 2.4 Projet Unity `GenofaunaViewer` : configuration

Constatations faites dans les fichiers du projet (`unity/GenofaunaViewer`) :

| Point | Valeur constatée | Fichier |
| --- | --- | --- |
| Version Unity | `6000.6.12f1 (ab2f669eaf9f)` | `ProjectSettings/ProjectVersion.txt` |
| Mode de l'éditeur | `m_DefaultBehaviorMode: 1` (2D) | `ProjectSettings/EditorSettings.asset` |
| Pipeline de rendu | URP 17.6.0, `m_RendererType: 1`, `Renderer2D.asset` présent (URP 2D) | `Packages/manifest.json`, `Assets/Settings/` |
| Paquets 2D | `com.unity.2d.sprite`, tilemap, animation, etc. | `Packages/manifest.json` |
| Scène du build en position 0 | `Assets/Scenes/Main.unity` (activée) | `ProjectSettings/EditorBuildSettings.asset` |
| Unity Cloud | `cloudEnabled: 0`, `cloudProjectId` vide | `ProjectSettings/ProjectSettings.asset` |

Câblage C# ↔ Rust :

```
GenofaunaNative.cs
  L18: private const string Bibliotheque = "genofauna_ffi";
  L22: private static extern IntPtr gf_version();
  L26: public static extern IntPtr gf_monde_creer(ulong graine);
  L29: public static extern void gf_monde_pas(IntPtr monde, uint n);
  L32: public static extern ulong gf_monde_nombre_de_pas(IntPtr monde);
  L36: public static extern void gf_monde_detruire(IntPtr monde);
```

La scène `Main` contient bien le script de démonstration : le GUID du script `AffichageVersion.cs` (fichier `.meta`) est référencé par l'objet `Genofauna` de la scène, avec les paramètres attendus (graine 42, 100 pas) :

```
guid de AffichageVersion.cs : 9d1e146271b594e48a3728ca4ea79bf2
Main.unity L133: m_Name: Genofauna
Main.unity L148: m_Script: {fileID: 11500000, guid: 9d1e146271b594e48a3728ca4ea79bf2, type: 3}
Main.unity L151: graine: 42
Main.unity L152: nombreDePas: 100
Main.unity L179: m_Name: Main Camera
Main.unity L219: orthographic: 1
```

`AffichageVersion.cs` appelle `gf_version`, `gf_monde_creer(42)` et `gf_monde_pas(monde, 100)`, affiche `Genofauna <version>` et `<n> pas`, puis appelle `gf_monde_detruire` dans `OnDestroy` (destruction propre à la fermeture de la scène).

### 2.5 Projet Unity : exécution (preuve visuelle)

Capture d'écran fournie séparément (`unity-play-main.png`), prise par le porteur du projet en mode Play :

- titre de fenêtre : `GenofaunaViewer - Main - Windows, Mac, Linux - Unity 6.6 (6000.6.12f1)` ;
- hiérarchie : scène `Main` contenant `Main Camera` et `Genofauna` ;
- inspecteur : composant `AffichageVersion` (Graine, Nombre De Pas) ;
- onglet Game : texte centré **`Genofauna 0.1.0`** / **`100 pas`**.

« 0.1.0 » est la version du crate `genofauna-core` (identique à la sortie de `genofauna-lab version`, §2.2), et « 100 pas » est la valeur renvoyée par `gf_monde_nombre_de_pas` après `gf_monde_pas(monde, 100)`. Si la DLL avait été absente, le script aurait affiché un message d'erreur à la place (`DllNotFoundException` capturée).

Ce point n'a pas pu être reproduit automatiquement au moment du rapport (voir 5.1).

### 2.6 Intégration continue GitHub Actions

Workflow `.github/workflows/ci.yml` (Ubuntu) : `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.

Historique complet des exécutions (`gh run list`), toutes réussies :

```
e185fc2 | main   | success | 2026-12-06T14:08:58Z | CI : passage à actions/checkout v7 (Node.js 24)
6c4dcd9 | main   | success | 2026-12-06T14:06:09Z | Étape 1 : projet Unity GenofaunaViewer relié au cœur Rust
04c3e19 | main   | success | 2026-12-06T13:09:46Z | Étape 1 : structure du projet Genofauna
04c3e19 | master | success | 2026-12-06T13:08:53Z | Étape 1 : structure du projet Genofauna
```

Détail de la dernière exécution, qui porte sur le même commit que le dépôt local (`e185fc20af21254aa5297f8e9c9b48ce605aff3f`) :

```
job rust : success
  success - Run actions/checkout@v7
  success - Run rustup show
  success - Run cargo fmt --all --check
  success - Run cargo clippy --workspace --all-targets -- -D warnings
  success - Run cargo test --workspace
```

Extrait du journal CI :

```
test result: ok. 8 passed; 0 failed; …
test result: ok. 4 passed; 0 failed; …
test result: ok. 3 passed; 0 failed; …
```

Lien : https://github.com/emmanuelchauvin/Genofauna/actions/runs/47659101139 (dépôt privé).

## 3. Livrables : arborescence versionnée

Commits :

```
e185fc2 2026-12-06 15:08 CI : passage à actions/checkout v7 (Node.js 24)
6c4dcd9 2026-12-06 15:06 Étape 1 : projet Unity GenofaunaViewer relié au cœur Rust
04c3e19 2026-12-06 14:07 Étape 1 : structure du projet Genofauna
```

Fichiers suivis par git (90 au total ; les 44 fichiers de réglages générés par Unity sous `ProjectSettings/` et `Assets/Settings/` sont omis ici) :

```
.github/workflows/ci.yml
.gitignore
CLAUDE.md
Cargo.lock
Cargo.toml                                   # espace de travail (3 crates)
README.md
config/monde-defaut.toml
crates/genofauna-core/{Cargo.toml, src/lib.rs, src/config.rs, src/monde.rs, src/rng.rs, src/version.rs}
crates/genofauna-ffi/{Cargo.toml, build.rs, cbindgen.toml, include/genofauna.h, src/lib.rs}
crates/genofauna-lab/{Cargo.toml, src/main.rs}
docs/{DECISIONS.md, Etape-1.md, Fiche-projet-Genofauna.md, GLOSSAIRE.md, ROADMAP.md, SPEC.md}
rust-toolchain.toml
scripts/build-unity-plugin.ps1
unity/GenofaunaViewer/Assets/Editor/CreerSceneMain.cs (+ .meta)
unity/GenofaunaViewer/Assets/Scenes/Main.unity (+ .meta)
unity/GenofaunaViewer/Assets/Scripts/AffichageVersion.cs (+ .meta)
unity/GenofaunaViewer/Assets/Scripts/GenofaunaNative.cs (+ .meta)
unity/GenofaunaViewer/Packages/{manifest.json, packages-lock.json}
unity/GenofaunaViewer/.vscode/{extensions.json, launch.json, settings.json}
```

Exclus volontairement de git (`.gitignore`) : `target/`, les dossiers générés par Unity (`Library/`, `Temp/`, `Logs/`, `UserSettings/`, `*.csproj`, `*.sln`, `*.slnx`), ainsi que `Assets/Plugins/genofauna_ffi.dll` et son `.meta`, que le script régénère.

Correspondance avec l'arborescence d'Etape-1.md §3.1 : conforme, avec les écarts listés en 5.3 et 5.4.

Points de conformité à vérifier dans le code source :

- `genofauna-core` : aucune entrée-sortie ; dépendances limitées à `serde`, `rand`, `rand_chacha` ; `rng` repose sur `ChaCha8Rng` avec une graine `u64` et dérive des sous-générateurs (`deriver(graine, identifiant)`, un flux ChaCha par identifiant) ; `ConfigMonde` a les 6 champs exigés (`pas_de_temps` vaut 1/30 par défaut) ; `Monde::nouveau`, `pas`, `nombre_de_pas` ; `version()`.
- `genofauna-lab` : `clap` et `toml`, commandes `version` et `run --config --pas`.
- `genofauna-ffi` : `crate-type` inclut `cdylib` ; chaque fonction est protégée par `catch_unwind`, vérifie les pointeurs nuls et documente la propriété de la mémoire ; en-tête généré par cbindgen dans `include/genofauna.h`.
- `CLAUDE.md` : reprend les règles d'Etape-1.md §6 (glossaire, aucune entrée-sortie dans le cœur, déterminisme, tests, DECISIONS.md, fmt/clippy/test avant de terminer, ne pas anticiper).
- `docs/GLOSSAIRE.md` : les 14 termes exigés. `docs/SPEC.md` : les 8 principes, avec une section « À préciser » pour chacune des étapes 2 à 5. `docs/DECISIONS.md` : une ligne datée par décision.

## 4. Reproduire les vérifications

```
git clone https://github.com/emmanuelchauvin/Genofauna && cd Genofauna
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p genofauna-lab -- version
cargo run -p genofauna-lab --release -- run --config config/monde-defaut.toml --pas 100000
powershell -ExecutionPolicy Bypass -File scripts/build-unity-plugin.ps1   # Unity fermé
# Unity Hub : ouvrir unity/GenofaunaViewer, scène Main, Play
```

## 5. Écarts et limites connus

5.1 **L'affichage Unity n'est prouvé que visuellement.** Le critère 5 repose sur une capture d'écran prise par un humain. Aucun test automatisé ne lance Unity, et le journal de l'éditeur consulté pour ce rapport ne contenait pas la ligne `[Genofauna] version …, 100 pas` qu'écrit le script : ce journal ne couvrait pas la session du Play. Les preuves structurelles du §2.4 (scène, GUID du script, déclarations natives, DLL identique) corroborent la capture.

5.2 **La version de Unity n'est pas une LTS.** La spécification demande « Unity 6 (version LTS) ». Le projet utilise 6000.6.12f1, étiquetée « Pris en charge » et non « LTS » dans Unity Hub. L'écart est noté dans `docs/DECISIONS.md` : passer sur une LTS avant toute livraison.

5.3 **Le script n'existe qu'en version Windows.** La spécification indique `build-unity-plugin.*` ; seul `scripts/build-unity-plugin.ps1` existe, puisque le PC de développement est sous Windows. De plus, Unity verrouille la DLL une fois chargée : il faut fermer Unity avant de relancer le script (documenté dans le README).

5.4 **Choix techniques non imposés, mais justifiés dans DECISIONS.md :**
- `genofauna-ffi` a `crate-type = ["cdylib", "rlib"]`. `rlib` permet aux tests Rust d'appeler les fonctions `extern "C"`.
- cbindgen est utilisé en dépendance de compilation (`build.rs`), et non en outil installé à part.
- Les fonctions FFI qui prennent un pointeur sont déclarées `unsafe extern "C"`, avec une section `# Safety`. C'est sans effet sur l'interface C.
- L'affichage Unity passe par IMGUI (`OnGUI`), sans dépendance à un paquet d'interface.
- La scène `Main` est générée par un menu d'éditeur (`Genofauna > Créer la scène Main`) plutôt que construite à la main.
- Les spécifications d'origine ont été déplacées de `specifications/` vers `docs/`.

5.5 **La liste des scènes du build contient encore une entrée orpheline.** `ProjectSettings/EditorBuildSettings.asset` référence toujours `Assets/Scenes/SampleScene.unity`, scène supprimée (entrée activée, en position 1, après `Main`). C'est sans effet sur la démo, mais c'est à nettoyer.

5.6 **La vitesse mesurée n'est pas représentative.** À l'étape 1, `Monde::pas()` ne fait qu'incrémenter un compteur, d'où environ 2 milliards de pas par seconde et un temps affiché de 0,000 s. La boucle est protégée par `std::hint::black_box` pour que les pas soient réellement exécutés. Le critère (« affiche une vitesse ») est rempli, mais le chiffre n'aura de sens qu'à partir de l'étape 2.

5.7 **L'absence de fuite n'est pas vérifiée par un outil.** Le test FFI crée, fait avancer et détruit un monde, mais aucun détecteur de fuite (Miri, Valgrind, etc.) n'est utilisé. L'absence de fuite repose sur la lecture du code : `Box::into_raw` dans `gf_monde_creer`, `Box::from_raw` dans `gf_monde_detruire`.

5.8 **Deux versions de Rust coexistent.** `rust-toolchain.toml` fige la version 1.100.1 : rustup l'installe à côté du canal `stable` (même compilateur aujourd'hui).
