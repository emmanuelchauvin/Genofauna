# Genofauna

Moteur de faune virtuelle évolutive : des créatures crédibles, surprenantes et légères, décrites par un génome (corps + cerveau), créées par évolution dans un atelier hors ligne puis exécutées dans Unity.

Vision et feuille de route : [docs/Fiche-projet-Genofauna.md](docs/Fiche-projet-Genofauna.md), [docs/ROADMAP.md](docs/ROADMAP.md).

## Organisation

| Dossier | Contenu |
| --- | --- |
| `crates/genofauna-core` | Le cœur : génome, cerveau, règles du monde (bibliothèque sans entrées-sorties) |
| `crates/genofauna-lab` | L'atelier : exécutable en ligne de commande qui lance les simulations |
| `crates/genofauna-ffi` | Le pont vers Unity : bibliothèque native à interface C (en-tête dans `include/genofauna.h`) |
| `config/` | Paramètres du monde (TOML) |
| `docs/` | Spécifications, glossaire, journal des décisions |
| `scripts/` | Scripts utilitaires (compilation du plugin Unity) |
| `unity/GenofaunaViewer` | Projet Unity (visionneuse) |

## Prérequis

- Rust : la version est figée dans `rust-toolchain.toml` et installée automatiquement par `rustup`.
- Windows : Build Tools C++ de Visual Studio (charge de travail « Développement Desktop en C++ »).
- Unity 6 LTS, pour la visionneuse.

## Commandes

```
cargo build                       # compile tout
cargo test --workspace            # lance tous les tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check

# L'atelier
cargo run -p genofauna-lab -- version
cargo run -p genofauna-lab --release -- run --config config/monde-defaut.toml --pas 100000
```

## Plugin Unity

```
powershell -ExecutionPolicy Bypass -File scripts/build-unity-plugin.ps1
```

Le script compile `genofauna-ffi` en mode release et copie `genofauna_ffi.dll` dans `unity/GenofaunaViewer/Assets/Plugins/`.

Unity verrouille la DLL dès qu'elle est chargée (premier Play) : pour recompiler le plugin, fermez Unity, lancez le script, puis rouvrez le projet.

Ouvrir `unity/GenofaunaViewer` dans Unity Hub, puis :

1. menu **Genofauna > Créer la scène Main** (une seule fois) ;
2. **Play** : l'écran affiche la version du cœur Rust et « 100 pas ».

Les déclarations C# des fonctions natives sont dans `Assets/Scripts/GenofaunaNative.cs` ; elles doivent rester alignées sur `crates/genofauna-ffi/include/genofauna.h`.
