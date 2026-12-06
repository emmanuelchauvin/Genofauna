# Règles pour les outils de codage IA

Le porteur du projet ne code pas en Rust : le code doit être lisible, commenté en français, et chaque étape doit se vérifier par des commandes simples.

## Avant toute modification

- Lire `docs/SPEC.md` et `docs/GLOSSAIRE.md`.
- L'étape en cours est décrite dans `docs/ROADMAP.md` (et `docs/Etape-1.md` pour l'étape 1).

## Vocabulaire

- Utiliser le vocabulaire du glossaire, en français, pour les noms de types et de fonctions métier (`Monde`, `Creature`, `Genome`).
- Les noms techniques génériques peuvent rester en anglais.
- Commentaires et documentation en français.

## Architecture

- `crates/genofauna-core` : génome, cerveau, règles du monde. **Aucune entrée-sortie** (pas de fichiers, pas de console, pas de réseau).
- `crates/genofauna-lab` : l'atelier en ligne de commande ; tout ce qui touche au disque est ici.
- `crates/genofauna-ffi` : le pont vers Unity (interface C). Aucune panique ne traverse la frontière C, les pointeurs nuls sont vérifiés, la propriété de la mémoire est documentée.
- Unity ne réimplémente jamais une règle du monde : le cœur Rust est la seule source de vérité.
- Dépendances de `genofauna-core` autorisées : `serde`, `rand`, `rand_chacha`. Toute autre dépendance est justifiée dans `docs/DECISIONS.md`.

## Déterminisme

- Tout tirage aléatoire passe par le module `rng` de `genofauna-core`, jamais par `rand::thread_rng()` ni `rand::rng()`.
- Pas d'itération sur une `HashMap` dont l'ordre influence la simulation : utiliser `Vec` ou `BTreeMap`.
- Simulation mono-fil pour l'instant ; le parallélisme viendra plus tard, entre simulations indépendantes.

## Méthode

- Chaque nouvelle fonctionnalité arrive avec ses tests.
- Toute décision technique notable est ajoutée sur une ligne datée dans `docs/DECISIONS.md`.
- Ne pas anticiper les étapes suivantes.
- Avant de terminer une tâche :

  ```
  cargo fmt --all
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  ```
