# Genofauna — Spécifications du monde

Principes qui guident les étapes 2 à 5. Toute modification de ces principes est notée dans `DECISIONS.md`.

## Principes

1. **Monde 2D continu**, fermé par des murs, avec un pas de temps fixe.
2. **Déplacements simplifiés** : position, vitesse, orientation, inertie, frottement ; pas de moteur physique.
3. **Énergie totale limitée** dans le monde ; la nourriture repousse lentement.
4. **Corps à morphologie contrainte**, symétrie bilatérale imposée.
5. **Cerveau minimal au départ**, qui grandit par mutations (inspiration NEAT, implémentation maison).
6. **Reproduction asexuée** au départ ; pas de score explicite, la sélection vient de la survie dans le monde.
7. **Déterminisme total** : même graine, même configuration, même résultat.
8. **Le cœur Rust est la seule source de vérité des règles** ; Unity ne réimplémente jamais une règle du monde.

## Étape 2 — Monde 2D minimal

Référence détaillée : `docs/Etape-2.md`.

### Unités et repère

- Distances en **unités de monde** (u) ; temps en **secondes simulées** ; un pas dure `pas_de_temps` (1/30 s par défaut).
- Angles en **radians**, 0 = vers +x, sens trigonométrique ; orientation ramenée dans [0, 2π).
- Origine en bas à gauche ; le monde couvre `[0, largeur] × [0, hauteur]`.
- Flottants `f32` partout dans la simulation.

### Entités

- Chaque entité a un identifiant `u64` unique, attribué dans l'ordre de création à partir de **1** et jamais réutilisé (0 est réservé au générateur aléatoire du monde).
- Les entités sont stockées dans des listes triées par identifiant, sans `HashMap`.
- **Granules** : immobiles (position, rayon `rayon_granule`, énergie `energie_par_granule`). Elles ne bloquent pas les corps.
- **Billes d'essai** : corps mobiles de rayon 1 et de masse 1, sans cerveau. À chaque pas, chacune reçoit une force aléatoire (direction uniforme, intensité uniforme dans [0, 5]), tirée avec son propre générateur `rng::deriver(graine, identifiant)`. Elles ne consomment ni ne produisent d'énergie.

### Physique (corps physique)

Intégration d'Euler semi-implicite, pour `dt = pas_de_temps` :

1. `vitesse += force / masse × dt`
2. `vitesse ×= max(0, 1 − frottement × dt)`
3. `position += vitesse × dt`
4. Même chose en rotation, avec `couple`, `vitesse_angulaire`, `frottement_angulaire` et le moment d'inertie `masse × rayon² / 2`.
5. Remise à zéro de `force` et `couple`.

### Collisions

- **Murs** : un corps qui dépasse est replacé contre le mur (en tenant compte de son rayon) ; sa vitesse perpendiculaire au mur est inversée et multipliée par `restitution_murs`.
- **Corps contre corps** : disques. Les corps qui se chevauchent sont séparés en proportion inverse de leur masse, et la vitesse relative qui les rapproche est annulée (choc mou, quantité de mouvement conservée). Chaque paire est traitée une seule fois, dans l'ordre croissant des identifiants, en ne considérant que les paires trouvées par la grille spatiale (jamais une double boucle sur tous les corps).

### Nourriture et budget d'énergie

- L'énergie est comptée en **millièmes entiers** (`Energie`, 1 unité = 1 000) : les transferts sont exacts. La configuration reste décimale et est convertie à la création du monde (arrondi au millième le plus proche).
- Au démarrage, le **réservoir** contient `energie_totale_max`. Chaque granule prend son énergie dans le réservoir ; une granule retirée la lui rend. Granules + réservoir = `energie_totale_max`, exactement (à l'étape 3, les créatures forment un troisième compartiment).
- Démarrage : `granules_initiales` granules, tant que le réservoir le permet.
- Repousse : un accumulateur reçoit `debit_nourriture × dt` à chaque pas ; tant qu'il atteint 1 et que le réservoir contient `energie_par_granule`, une granule naît et l'accumulateur perd 1. Si le réservoir ne suffit pas ou qu'aucune place n'est trouvée, l'accumulateur est plafonné à 1 (pas de rafale de repousse plus tard).
- Position : uniforme dans le monde, à `rayon_granule` des murs, sans chevaucher une autre granule (1 tirage + 10 nouveaux tirages au plus ; sinon la repousse s'arrête pour ce pas).
- **Retraits groupés** : une granule retirée pendant un pas est marquée et sort aussitôt de la grille ; les `Vec` sont compactés une seule fois, en fin de pas, en gardant l'ordre des identifiants. `retirer_granule(id)`, appelé entre deux pas, rend l'énergie au réservoir et compacte aussitôt.

### Ordre d'un pas

`Monde::pas()` exécute toujours, dans cet ordre :

1. Repousse de la nourriture.
2. Forces (billes d'essai ; plus tard, les créatures).
3. Intégration des corps.
4. Collisions avec les murs.
5. Reconstruction de la grille des corps mobiles.
6. Collisions entre corps.
7. Retraits groupés (compactage des `Vec`).
8. Incrément du compteur de pas.

### Empreinte

`Monde::empreinte()` résume tout l'état du monde (FNV-1a 64 bits sur les octets des champs, flottants bit pour bit, entités parcourues par identifiant, position des générateurs aléatoires). Deux mondes de même graine et de même configuration ont la même empreinte après le même nombre de pas, sur la même machine.

## Étape 3 — Créature faite à la main

À préciser.

## Étape 4 — Visionneuse Unity

À préciser.

## Étape 5 — Évolution et prédateur

À préciser.
