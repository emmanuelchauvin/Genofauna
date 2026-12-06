# Genofauna

Moteur de faune virtuelle évolutive : des créatures crédibles, surprenantes et légères, décrites par un génome (corps + cerveau), créées par évolution dans un atelier hors ligne puis exécutées dans Unity.

Vision et feuille de route : [docs/Fiche-projet-Genofauna.md](docs/Fiche-projet-Genofauna.md), [docs/ROADMAP.md](docs/ROADMAP.md).

## Organisation

| Dossier | Contenu |
| --- | --- |
| `crates/genofauna-core` | Le cœur : génome, cerveau, règles du monde (bibliothèque sans entrées-sorties) |
| `crates/genofauna-lab` | L'atelier : exécutable en ligne de commande qui lance les simulations |
| `crates/genofauna-ffi` | Le pont vers Unity : bibliothèque native à interface C (en-tête dans `include/genofauna.h`) |
| `config/` | Paramètres du monde (TOML) : `monde-defaut.toml`, `comparaison.toml` (démo de l'étape 3) |
| `docs/` | Spécifications, glossaire, journal des décisions |
| `scripts/` | Scripts utilitaires (compilation du plugin Unity) |
| `unity/GenofaunaViewer` | Projet Unity (visionneuse) |

## Prérequis

- Rust : la version est figée dans `rust-toolchain.toml` et installée automatiquement par `rustup`.
- Windows : Build Tools C++ de Visual Studio (charge de travail « Développement Desktop en C++ »).
- Unity 6.3 LTS (6000.3.30f1), pour la visionneuse.

## Commandes

```
cargo build                       # compile tout
cargo test --workspace            # lance tous les tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check

# L'atelier
cargo run -p genofauna-lab -- version
cargo run -p genofauna-lab --release -- run --config config/monde-defaut.toml --pas 100000
cargo run -p genofauna-lab --release -- determinisme --config config/monde-defaut.toml --pas 100000
cargo run -p genofauna-lab --release -- comparer --config config/comparaison.toml --pas 30000 --graines 10
cargo run -p genofauna-lab --release -- run --config config/comparaison.toml --pas 30000 --rejeu target/demo.gfrj
cargo run -p genofauna-lab --release -- rejeu-info target/demo.gfrj
cargo run -p genofauna-lab --release -- rejeu-verifier target/demo.gfrj

# Test long de la démo de l'étape 3 (ignoré par défaut)
cargo test --release -p genofauna-lab -- --ignored
```

### `genofauna-lab run`

Fait tourner un monde, affiche une ligne de statistiques à intervalle régulier puis, à la fin, le nombre de pas, le temps réel, la vitesse (pas par seconde) et l'empreinte finale de l'état du monde.

| Option | Rôle |
| --- | --- |
| `--config <fichier>` | Configuration du monde (défaut : `config/monde-defaut.toml`) |
| `--pas <N>` | Nombre de pas (défaut : 1000) |
| `--graine <N>` | Remplace la graine de la configuration |
| `--billes <N>` | Remplace le nombre de billes d'essai |
| `--creatures <N>` | Remplace le nombre de créatures |
| `--cerveau <type>` | Remplace le cerveau des créatures : `braitenberg`, `hasard` ou `immobile` |
| `--rapport <N>` | Une ligne de statistiques tous les N pas (défaut : 10 000) |
| `--csv <fichier>` | Écrit aussi les statistiques dans un fichier CSV |
| `--rejeu <fichier.gfrj>` | Enregistre aussi la simulation dans un fichier de rejeu (voir `docs/FORMAT-REJEU.md`) |
| `--rejeu-pas <k>` | Une image de rejeu tous les k pas (défaut : 1) |

S'il y avait des créatures et qu'elles sont toutes mortes, la simulation s'arrête d'elle-même et le signale.

Exemples :

```
cargo run -p genofauna-lab --release -- run --pas 100000 --billes 500 --csv target/stats.csv
cargo run -p genofauna-lab --release -- run --config config/comparaison.toml --pas 30000 --rapport 1000 --cerveau hasard
```

### `genofauna-lab determinisme`

Fait tourner deux fois le même monde et compare leurs empreintes à chaque rapport. Affiche « Déterministe : oui » (code de sortie 0), ou « Déterministe : NON » avec le premier pas de divergence constaté (code 1). Accepte les mêmes options que `run`, sauf `--csv`.

### `genofauna-lab comparer`

Pour chaque graine de 1 à N, fait tourner le même monde avec chacun des trois cerveaux (`braitenberg`, `hasard`, `immobile`), puis affiche, par cerveau : la durée de vie moyenne (les créatures encore vivantes comptent avec leur âge actuel), les granules mangées par créature et les survivantes à la fin. Les simulations tournent en parallèle (une par fil) ; le résultat ne dépend pas du nombre de fils.

| Option | Rôle |
| --- | --- |
| `--config <fichier>` | Configuration du monde, avec une section `[creatures]` (défaut : `config/comparaison.toml`) |
| `--pas <N>` | Nombre de pas maximal de chaque simulation (défaut : 30 000) |
| `--graines <N>` | Graines 1 à N (défaut : 10) |

### `genofauna-lab rejeu-info <fichier.gfrj>`

Décrit un fichier de rejeu, en lignes `clé : valeur` :
- l'en-tête ;
- le nombre d'images, le dernier pas et la durée simulée ;
- les créatures nées et vivantes à la fin ;
- le nombre d'événements de chaque type ;
- les contrôles, la taille du fichier ;
- l'avertissement éventuel, si le fichier est tronqué.

### `genofauna-lab rejeu-verifier <fichier.gfrj>`

Refait la simulation d'un rejeu (configuration et graine de l'en-tête) et compare les empreintes aux contrôles enregistrés, puis à l'empreinte finale.

Affiche « Rejeu conforme : oui » (code de sortie 0), ou « Rejeu conforme : non » avec la première image divergente (code 1).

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
