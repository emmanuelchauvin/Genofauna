# Genofauna — Étape 8a : Temps réel interactif 2D (Unity 6.7 LTS)

Version : 13 décembre 2026
Prérequis : étape 7 close (`docs/PREUVES-ETAPE-7.md`, 266 tests verts, continent `2 × 2` stable sur 40 h).

## 1. Objectif

Valider **toute la boucle de jeu en temps réel** dans Unity 6.7 LTS **avant** le passage à la 3D (étape 8b) :
- simuler le **continent `2 × 2` (`Archipel`) en direct** via `genofauna-ffi` (sans passer par des fichiers `.gfrj`), en parallèle CPU (`rayon`) ;
- offrir une **carte interactive** des 4 biomes (`savane`, `foret`, `polaire`, `aride`) avec zoom fluide par îlot et visualisation des frontières (bords ouverts et **passages cycliques** ouverts/fermés en direct) ;
- permettre l'**inspection vivante** d'une créature : vie intérieure (`faim`, `peur`, `fatigue`, effort moteur) et **cerveau CTRNN en direct** (entrées, boucles récurrentes, constantes de temps `τ`, activations `h(t)`) ;
- offrir les **interactions du propriétaire** : capture, transfert direct d'un îlot à un autre (conservation d'énergie continentale exacte) et import/export manuel au format bestiaire autonome (`CreatureExportee` JSON v1).

## 2. Architecture

### 2.1 Cœur Rust (`crates/genofauna-core`)
- `Archipel::avancer_pas_avec(n_pas, executer)` : avance d'un nombre arbitraire de pas (ex. `1` pas/image à `×1` pour 30 Hz fluide, ou `25–50` pas/image à `×50`) tout en synchronisant les migrations exactement tous les `pas_synchronisation` pas (empreinte strictement identique bit à bit à `avancer_tranche_avec`).
- `Archipel::transferer_creature(depuis, id, vers)` : capture une créature vivante d'un îlot et la dépose dans un autre îlot du continent en conservant l'énergie globale du continent au millième exact (avec retour en arrière sûr si l'îlot cible est plein).

### 2.2 Pont natif C (`crates/genofauna-ffi`)
- Poignée opaque `ArchipelFfi` pilotée depuis Unity :
  - création depuis un fichier TOML d'archipel (`config/archipel-2x2-7b-ctrnn.toml`), avec chargement optionnel de populations pré-évoluées (ex. `target/plan-a-vague1-7b-40h`) ou de génomes de départ (`genomes/proies-5a.json:210;genomes/predateur-amorce.json:15`) ;
  - avancement parallèle (`rayon`), lecture en tampons plats (`GfStatIlot`, `GfLienFrontiere`, `GfCreature`, `GfGranule`, obstacles) sans allocation par image ;
  - détail JSON à la demande uniquement pour la créature sélectionnée (organes, cônes de vue, valeurs d'entrées/sorties, neurones cachés CTRNN `τ` + `h(t)`, câbles actifs/inactifs) ;
  - transfert entre îlots, export JSON autonome (`CreatureExportee`) et import JSON dans un îlot (prélèvement sur le réservoir tampon).
- Toutes les fonctions FFI existantes des étapes 1 à 5c (`gf_version`, `gf_monde_*`, `gf_obstacles_depuis_config`) restent strictement inchangées.

### 2.3 Scène Unity 6.7 (`unity/GenofaunaViewer`)
- Scène dédiée `Assets/Scenes/Continent.unity` (créée par `Genofauna > Créer la scène Continent 2×2` et placée en tête du build ; la scène `Visionneuse.unity` reste disponible pour les rejeux `.gfrj`).
- `RenduContinent.cs` : maillage unique dynamique (`TamponMaillage`) dessinant les 4 biomes en grille `2 × 2` (fond typé par biome, zone froide polaire, fourrés de forêt, indicateur de saison tournante, frontières ouvertes & ponts cycliques, granules/carcasses, créatures avec modes couleur Régime / Énergie / Peur / Fatigue / Origine, anneau de sélection, cônes de vision et trace).
- `ContinentTempsReel.cs` : contrôle temps réel (pause, `×0,5` à `×50`, choix du scénario de départ « Champions 40 h » ou « Départ neuf »), navigation continent/îlots (`0`, `1`–`4`, `F`), inspecteur enrichi (barres de vie intérieure + schéma cérébral CTRNN) et panneau bestiaire (transfert direct, export/import `.json` dans `bestiaire/`).

## 3. Critères de validation
- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` : **0 avertissement, 100 % verts** (dont tests dédiés `avancer_pas_avec`, `transferer_creature` et FFI `ArchipelFfi`).
- Compilation `--release` de `genofauna_ffi.dll` et copie dans `unity/GenofaunaViewer/Assets/Plugins/`.
- Génération sans erreur de `Assets/Scenes/Continent.unity` via Unity 6.7 LTS en mode batch + validation des tests EditMode existants.
- Démo prête à lancer d'un clic sur **Play** dans Unity 6.7 LTS.
