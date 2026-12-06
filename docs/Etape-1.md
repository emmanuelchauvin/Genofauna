# Genofauna — Étape 1 : Fondations

Document destiné à l'outil de codage. Version : 6 décembre 2026.

## 1. Contexte en bref

Genofauna est un moteur de faune virtuelle évolutive. Des créatures 2D (puis 3D) ont un génome qui décrit leur corps et leur cerveau. L'évolution se fait dans un **atelier** : un simulateur sans rendu, en Rust. Le **cœur** (génome, cerveau, règles du monde) est écrit une seule fois en Rust et compilé aussi en bibliothèque native appelée par **Unity**, qui sert au rendu et à l'interaction.

Le porteur du projet ne code pas en Rust lui-même : le code doit être lisible, commenté en français pour les explications, et chaque étape doit se vérifier par des commandes simples.

## 2. Objectif de l'étape 1

Poser une structure de projet propre, testée et documentée, sur laquelle les étapes suivantes viendront se greffer. **Aucune logique de simulation n'est attendue à cette étape**, seulement le squelette, les conventions et un premier aller-retour Rust → Unity.

## 3. Livrables

### 3.1 Arborescence du dépôt

```
genofauna/
├── Cargo.toml                 # espace de travail Rust
├── rust-toolchain.toml        # version stable de Rust figée
├── README.md                  # comment compiler, tester, lancer
├── CLAUDE.md                  # règles pour les outils de codage IA (voir §6)
├── docs/
│   ├── ROADMAP.md             # feuille de route (fournie)
│   ├── SPEC.md                # spécifications du monde (voir §5)
│   ├── GLOSSAIRE.md           # vocabulaire du projet (voir §5)
│   └── DECISIONS.md           # journal des décisions techniques, une ligne datée par décision
├── crates/
│   ├── genofauna-core/        # bibliothèque : génome, cerveau, monde
│   ├── genofauna-lab/         # exécutable : l'atelier en ligne de commande
│   └── genofauna-ffi/         # bibliothèque native (cdylib) pour Unity
├── config/
│   └── monde-defaut.toml      # paramètres du monde par défaut
├── unity/
│   └── GenofaunaViewer/       # projet Unity
└── scripts/
    └── build-unity-plugin.*   # compile genofauna-ffi et copie le binaire dans Unity
```

### 3.2 Crate `genofauna-core`

Bibliothèque pure : **aucune entrée-sortie** (pas de fichiers, pas de console, pas de réseau). Tout ce qui touche au disque est dans `genofauna-lab`.

Modules à créer, avec seulement les types de base et des tests :

- `rng` : générateur aléatoire déterministe.
  - Utiliser `rand_chacha::ChaCha8Rng`, initialisé par une graine `u64`.
  - Fournir une fonction pour dériver des sous-générateurs indépendants à partir d'une graine et d'un identifiant (utile plus tard pour chaque créature).
- `config` : structure `ConfigMonde` (dérivant `serde::Deserialize`) avec au minimum :
  - `graine: u64`
  - `largeur: f32`, `hauteur: f32`
  - `pas_de_temps: f32` (par défaut 1/30)
  - `energie_totale_max: f32`
  - `debit_nourriture: f32` (granules par seconde simulée)
- `monde` : structure `Monde` vide avec `Monde::nouveau(config)`, `Monde::pas()` (ne fait rien pour l'instant, incrémente seulement un compteur de pas) et `Monde::nombre_de_pas()`.
- `version` : fonction `version() -> &'static str` qui renvoie la version du crate.

Dépendances autorisées : `serde`, `rand`, `rand_chacha`. Toute autre dépendance doit être justifiée dans `docs/DECISIONS.md`.

### 3.3 Crate `genofauna-lab`

Exécutable en ligne de commande (utiliser `clap`).

Commandes à implémenter :

- `genofauna-lab version` : affiche la version du cœur.
- `genofauna-lab run --config config/monde-defaut.toml --pas 1000` : charge la configuration, crée le monde, exécute N pas, affiche le nombre de pas effectués et le temps écoulé (pas par seconde).

Lecture de la configuration avec `toml`. Messages d'erreur clairs en français si le fichier est absent ou invalide.

### 3.4 Crate `genofauna-ffi`

Bibliothèque native (`crate-type = ["cdylib"]`) à interface C, pour Unity.

Fonctions à exposer à cette étape :

- `gf_version() -> *const c_char` : renvoie la version sous forme de chaîne C terminée par zéro, à durée de vie statique.
- `gf_monde_creer(graine: u64) -> *mut Monde` : crée un monde avec la configuration par défaut et cette graine.
- `gf_monde_pas(monde: *mut Monde, n: u32)` : exécute n pas.
- `gf_monde_nombre_de_pas(monde: *const Monde) -> u64`.
- `gf_monde_detruire(monde: *mut Monde)` : libère la mémoire.

Règles :

- Aucune panique ne doit traverser la frontière C : entourer le code de `std::panic::catch_unwind` et renvoyer une valeur neutre en cas d'erreur.
- Vérifier les pointeurs nuls.
- Documenter chaque fonction (propriété de la mémoire, qui libère quoi).
- Générer un en-tête C avec `cbindgen` dans `crates/genofauna-ffi/include/genofauna.h`.

### 3.5 Projet Unity `GenofaunaViewer`

- Projet Unity 6 (version LTS), modèle 2D (URP 2D si disponible).
- Le binaire de `genofauna-ffi` est copié dans `Assets/Plugins/` par le script `scripts/build-unity-plugin`.
- Un script C# `GenofaunaNative.cs` déclare les fonctions natives avec `[DllImport("genofauna_ffi")]`.
- Une scène `Main` avec un texte à l'écran qui affiche :
  - la version renvoyée par `gf_version()` ;
  - le nombre de pas après avoir créé un monde et appelé `gf_monde_pas(monde, 100)` (doit afficher 100) ;
  - puis le monde est détruit proprement à la fermeture de la scène.
- Plateforme cible de départ : celle du PC de développement. Les autres plateformes viendront plus tard.

### 3.6 Configuration par défaut

`config/monde-defaut.toml` :

```toml
graine = 42
largeur = 200.0
hauteur = 200.0
pas_de_temps = 0.0333333
energie_totale_max = 10000.0
debit_nourriture = 5.0
```

## 4. Tests et qualité

- `cargo test` à la racine passe sans erreur.
- `cargo clippy --all-targets -- -D warnings` passe sans avertissement.
- `cargo fmt --check` passe.
- Tests minimum :
  - Le générateur aléatoire est déterministe : deux générateurs avec la même graine produisent la même suite de 1 000 nombres ; deux graines différentes produisent des suites différentes.
  - La configuration par défaut se charge sans erreur.
  - `Monde::pas()` appelé 1 000 fois donne `nombre_de_pas() == 1000`.
  - Les fonctions FFI créent, font avancer et détruisent un monde sans fuite (test Rust appelant les fonctions `extern "C"`).
- Intégration continue facultative mais bienvenue : un workflow GitHub Actions qui lance fmt, clippy et test.

## 5. Documents de référence à créer

### 5.1 `docs/GLOSSAIRE.md`

Termes à définir (une ou deux phrases chacun), à utiliser partout dans le code et les commentaires :

- **Monde** : l'espace 2D simulé, fermé par des murs.
- **Pas** : une avancée de la simulation d'une durée fixe (`pas_de_temps`).
- **Entité** : tout ce qui occupe le monde (créature, granule de nourriture).
- **Créature** : entité vivante dotée d'un corps, d'un cerveau et d'une énergie.
- **Granule** : unité de nourriture contenant de l'énergie.
- **Énergie** : ressource limitée ; bouger, percevoir et se reproduire en coûtent, manger en rapporte. Une créature meurt à zéro.
- **Génome** : la recette d'une créature (corps + cerveau + paramètres d'apprentissage).
- **Organe** : partie du corps ayant une fonction. Types : collecteur (bouche), générateur (reproduction), déplaceur (propulsion), tueur (attaque), capteur (perception).
- **Cerveau** : réseau de neurones (capteurs, cachés, actions) reliés par des câbles pondérés.
- **Câble** : connexion pondérée entre deux neurones.
- **Mutation** : modification aléatoire du génome lors de la reproduction.
- **Espèce** : groupe de créatures aux génomes proches.
- **Atelier** : le simulateur sans rendu où se fait l'évolution.
- **Graine** : nombre qui initialise le générateur aléatoire et rend une simulation reproductible.

### 5.2 `docs/SPEC.md`

Recopier les principes suivants, qui guideront les étapes 2 à 5 :

1. Monde 2D continu, fermé, pas de temps fixe.
2. Déplacements simplifiés : position, vitesse, orientation, inertie, frottement ; pas de moteur physique.
3. Énergie totale limitée dans le monde ; la nourriture repousse lentement.
4. Corps à morphologie contrainte, symétrie bilatérale imposée.
5. Cerveau minimal au départ, qui grandit par mutations (inspiration NEAT, implémentation maison).
6. Reproduction asexuée au départ ; pas de score explicite, la sélection vient de la survie dans le monde.
7. Déterminisme total : même graine, même configuration, même résultat.
8. Le cœur Rust est la seule source de vérité des règles ; Unity ne réimplémente jamais une règle du monde.

Laisser une section « À préciser » pour chaque étape suivante.

## 6. Contenu de `CLAUDE.md` (règles pour l'outil de codage)

- Lire `docs/SPEC.md` et `docs/GLOSSAIRE.md` avant toute modification.
- Utiliser le vocabulaire du glossaire, en français, pour les noms de types et de fonctions métier (`Monde`, `Creature`, `Genome`) ; les noms techniques génériques peuvent rester en anglais.
- `genofauna-core` ne fait aucune entrée-sortie.
- Déterminisme :
  - Tout tirage aléatoire passe par le générateur de `rng`, jamais par `rand::thread_rng()`.
  - Pas d'itération sur une `HashMap` dont l'ordre influence la simulation : utiliser `Vec` ou `BTreeMap`.
  - Simulation mono-fil pour l'instant ; le parallélisme viendra plus tard, entre simulations indépendantes.
- Chaque nouvelle fonctionnalité arrive avec ses tests.
- Toute décision technique notable est ajoutée sur une ligne datée dans `docs/DECISIONS.md`.
- Avant de terminer une tâche : `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Ne pas anticiper les étapes suivantes : pas de génome, pas de cerveau, pas de physique à l'étape 1.

## 7. Définition de « terminé »

L'étape 1 est terminée quand :

- [ ] `cargo test`, `cargo clippy` et `cargo fmt --check` passent à la racine.
- [ ] `genofauna-lab version` affiche la version.
- [ ] `genofauna-lab run --config config/monde-defaut.toml --pas 100000` affiche 100000 pas et une vitesse en pas par seconde.
- [ ] Le script `build-unity-plugin` compile la bibliothèque native et la copie dans Unity.
- [ ] La scène Unity `Main` affiche la version et « 100 pas » lus depuis la bibliothèque Rust.
- [ ] `README.md`, `CLAUDE.md`, `docs/SPEC.md`, `docs/GLOSSAIRE.md` et `docs/DECISIONS.md` existent et sont à jour.

## 8. Hors périmètre

- Nourriture, créatures, perception, cerveau, génome, mutations.
- Rendu des entités dans Unity (étape 4).
- Fichier de rejeu (étape 4).
- Optimisation des performances.
