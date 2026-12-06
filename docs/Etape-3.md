# Genofauna — Étape 3 : Créature faite à la main

Document destiné à l'outil de codage. Version : 6 décembre 2026.
Prérequis : étape 2 terminée (commit `66991f4`).

## 1. Objectif

Valider le monde et ses règles avant toute évolution, avec une créature au corps fixe et au cerveau câblé à la main, façon véhicule de Braitenberg. Elle perçoit la nourriture, se déplace, mange, dépense de l'énergie et meurt quand elle n'en a plus. L'énergie du monde circule en cycle fermé.

**Démo de fin** : sur 10 graines, des créatures câblées à la main vivent nettement plus longtemps et mangent nettement plus que des créatures au comportement aléatoire, dans un monde où la nourriture est rare. Si ce n'est pas le cas, on corrige le monde avant d'aller plus loin.

## 2. Préalables (commit séparé)

### 2.1 Énergie en nombres entiers

Le cycle fermé de l'énergie exige une conservation **exacte**, ce que des `f32` additionnés pendant des millions de pas ne garantissent pas.

- Créer un type `Energie(i64)` qui compte l'énergie en **millièmes** (1 unité d'énergie = 1 000).
- Toute l'énergie stockée dans le monde (granules, créatures, réservoir) utilise ce type. Les transferts sont des additions et soustractions entières.
- La configuration reste écrite en nombres décimaux dans le TOML ; la conversion se fait au chargement (arrondi au millième le plus proche).
- Les statistiques et le CSV affichent l'énergie en unités décimales.
- Adapter les tests de l'étape 2 en conséquence. Les empreintes de référence de l'étape 2 changeront : noter les nouvelles dans `docs/DECISIONS.md`.

### 2.2 Retraits groupés

Les créatures vont manger en continu. Remplacer les retraits immédiats (`Vec::remove`) par des **retraits groupés** : pendant le pas, on marque les entités à retirer ; en fin de pas, une seule passe `retain` compacte chaque `Vec`. L'ordre des identifiants est conservé, le coût devient O(n) une fois par pas au lieu d'une fois par retrait. Mettre à jour la grille des granules en conséquence.

## 3. Le cycle fermé de l'énergie

Règle centrale de l'étape, à documenter dans `docs/SPEC.md` :

> L'énergie totale du monde est constante. Elle se répartit entre trois compartiments : **les granules**, **les créatures** et **le réservoir** (l'énergie libre, pas encore repoussée).

- **Repousse** : une granule ne peut apparaître que si le réservoir contient au moins `energie_par_granule`. Elle prend son énergie dans le réservoir.
- **Manger** : l'énergie passe de la granule à la créature.
- **Dépenser** (métabolisme, mouvement, perception) : l'énergie passe de la créature au réservoir.
- **Mourir** : l'énergie restante de la créature devient des granules déposées autour de son corps (une carcasse), autant que possible ; le reste éventuel retourne au réservoir.
- **Naître** (démarrage) : l'énergie initiale d'une créature est prise dans le réservoir.

**Invariant** : à chaque pas, `granules + créatures + réservoir == energie_totale_max`, exactement (en millièmes). Il remplace la notion de « budget restant » de l'étape 2 : le budget restant devient simplement le réservoir.

Au démarrage, le réservoir contient `energie_totale_max`. On crée d'abord les créatures, puis les granules initiales, chacune prenant son énergie dans le réservoir.

## 4. Spécifications

### 4.1 Configuration

Ajouter une section `[creatures]` (structure `ConfigCreatures`) à `ConfigMonde`, avec validation et messages en français :

| Champ | Type | Défaut | Rôle |
| --- | --- | --- | --- |
| `nombre` | u32 | 0 | Créatures créées au démarrage |
| `cerveau` | texte | `"braitenberg"` | `"braitenberg"`, `"hasard"` ou `"immobile"` |
| `rayon` | f32 | 1.5 | Rayon du corps |
| `masse` | f32 | 1.0 | Masse |
| `energie_initiale` | f32 | 50.0 | Énergie à la naissance |
| `energie_max` | f32 | 150.0 | Au-delà, la créature ne mange plus |
| `cout_base` | f32 | 0.5 | Métabolisme, par seconde |
| `cout_deplaceur` | f32 | 0.5 | Par déplaceur, par seconde, à pleine poussée |
| `cout_oeil` | f32 | 0.05 | Par œil, par seconde |
| `force_deplaceur` | f32 | 3.0 | Poussée maximale d'un déplaceur |
| `portee_oeil` | f32 | 15.0 | Distance de vision |
| `demi_angle_oeil` | f32 | 0.8 | Demi-ouverture du cône de vision (radians) |
| `angle_oeil` | f32 | 0.5 | Décalage de chaque œil par rapport à l'avant (radians) |

Créer aussi `config/comparaison.toml`, un monde où la nourriture est rare, utilisé pour la démo :

```toml
graine = 42
largeur = 200.0
hauteur = 200.0
energie_totale_max = 3000.0
debit_nourriture = 1.0
granules_initiales = 50
# autres champs : valeurs par défaut de l'étape 2

[creatures]
nombre = 20
```

Les valeurs ci-dessus sont un point de départ. Si la démo ne discrimine pas les deux cerveaux (monde trop riche ou trop pauvre), les ajuster et noter les valeurs retenues et la raison dans `docs/DECISIONS.md`.

### 4.2 Le corps de la créature

Corps fixe, symétrique, décrit dans le repère de la créature (avant = +x local) :

- **Tronc** : un `CorpsPhysique` de rayon `rayon` et de masse `masse`.
- **Deux yeux** : orientés à `+angle_oeil` (gauche) et `−angle_oeil` (droit) par rapport à l'avant.
- **Deux déplaceurs** : placés sur les flancs, à `±rayon` de l'axe, poussant vers l'avant.
- **Une bouche** : un point à l'avant, à la distance `rayon` du centre, avec un rayon de capture égal à `rayon_granule + 0.3`.

Structurer le code pour que ce corps soit décrit par des **données** (une liste d'organes avec leur type, leur position et leur orientation locales), et non codé en dur dans la physique : à l'étape 5, c'est le génome qui fournira cette liste.

### 4.3 Perception

Chaque œil renvoie une **intensité de nourriture** dans `[0, 1]` :

- Pour chaque granule dans la portée (recherche par la grille), calculer `proximite = 1 − distance / portee_oeil` et `alignement = 1 − |angle relatif à l'axe de l'œil| / demi_angle_oeil` (0 hors du cône).
- L'intensité est le **maximum** de `proximite × alignement` sur toutes les granules (la plus visible l'emporte, pas de saturation par accumulation).

Prévoir une structure de perception par **canaux** (`nourriture` à cette étape), pour ajouter plus tard les canaux `proie`, `predateur`, `mur`, `humain` sans tout réécrire.

### 4.4 Le cerveau

Créer dès maintenant la structure générique qui servira à l'évolution :

- `Cerveau` : des neurones d'entrée (un par sortie de capteur), des neurones de sortie (un par commande d'organe) et des **câbles** `(source, cible, poids)`, plus un **biais** par neurone de sortie.
- Évaluation : `sortie = borner(biais + Σ poids × entrée, 0, 1)`. Pas de neurone caché à cette étape, mais la structure ne doit pas l'interdire.
- Les sorties commandent les déplaceurs : 0 = arrêt, 1 = pleine poussée.

Trois cerveaux, choisis par `creatures.cerveau` :

- **`braitenberg`** : câblage croisé excitateur (œil gauche → déplaceur droit, œil droit → déplaceur gauche), poids 1.0, biais 0.3 sur chaque déplaceur pour avancer et explorer en l'absence de nourriture. Résultat attendu : la créature tourne vers la nourriture et fonce dessus.
- **`hasard`** : chaque déplaceur reçoit une commande aléatoire dans `[0, 1]`, tirée à chaque pas avec le sous-générateur de la créature (`rng::deriver(graine, identifiant)`). Même corps, mêmes coûts : c'est le témoin.
- **`immobile`** : commandes nulles. Deuxième témoin, qui mesure le seul coût du métabolisme.

### 4.5 Mouvement

À chaque pas, pour une créature d'orientation θ :

- Force totale : `(commande_gauche + commande_droite) × force_deplaceur`, dirigée selon θ.
- Couple : `(commande_droite − commande_gauche) × force_deplaceur × rayon`. Un couple positif fait tourner dans le sens trigonométrique (vers la gauche) : le déplaceur droit qui pousse plus fort fait tourner la créature vers la gauche.

Le reste (intégration, frottements, murs, collisions entre corps) réutilise la physique de l'étape 2. Créatures et billes d'essai se heurtent entre elles.

### 4.6 Manger

Après les collisions, chaque créature mange toutes les granules dont le centre est dans le rayon de capture de sa bouche, tant que son énergie reste sous `energie_max`. Ordre déterministe : créatures par identifiant croissant, granules par identifiant croissant. Une granule mangée est marquée pour retrait (retraits groupés, §2.2) et ne peut pas être mangée deux fois dans le même pas.

### 4.7 Dépenses et mort

- Dépense par pas : `(cout_base + cout_deplaceur × (commande_gauche + commande_droite) + cout_oeil × 2) × dt`, convertie en millièmes. Elle passe de la créature au réservoir.
- Si l'énergie de la créature est à zéro ou en dessous après la dépense, elle meurt. (La dépense ne peut pas rendre l'énergie négative : on prélève au plus ce qu'elle a.)
- **Carcasse** : à la mort, l'énergie restante est convertie en granules d'`energie_par_granule`, posées autour du corps (positions tirées dans un disque de rayon `3 × rayon` avec le générateur du monde, mêmes règles de non-chevauchement qu'à la repousse). Le reliquat qui ne fait pas une granule complète, ou qui ne trouve pas de place, retourne au réservoir.
- Garder pour chaque créature : âge (en pas), granules mangées, énergie totale mangée. À sa mort, ajouter ces valeurs aux statistiques cumulées.

### 4.8 Ordre d'un pas

`Monde::pas()` exécute désormais, dans cet ordre :

1. Repousse de la nourriture (depuis le réservoir).
2. Perception des créatures.
3. Évaluation des cerveaux.
4. Forces : déplaceurs des créatures, poussée aléatoire des billes.
5. Intégration des corps.
6. Collisions avec les murs.
7. Reconstruction de la grille des corps mobiles.
8. Collisions entre corps.
9. Repas.
10. Dépenses énergétiques.
11. Morts et carcasses.
12. Retraits groupés (compactage des `Vec` et mise à jour des grilles).
13. Incrément du compteur de pas.

Mettre à jour `docs/SPEC.md` avec cet ordre.

### 4.9 Statistiques et empreinte

- Ajouter aux statistiques : créatures vivantes, énergie dans les créatures, réservoir, granules mangées (cumul), morts (cumul), durée de vie moyenne des créatures mortes (en secondes simulées), énergie moyenne des vivantes.
- Ajouter les colonnes correspondantes au CSV.
- L'empreinte couvre maintenant les créatures : corps complet, énergie, âge, compteurs, position dans le flux de leur générateur.

### 4.10 Atelier `genofauna-lab`

- `run` : nouvelle option `--cerveau braitenberg|hasard|immobile` et `--creatures N`, qui remplacent la configuration. La simulation s'arrête d'elle-même si toutes les créatures sont mortes (si `nombre` > 0), en le signalant.
- Nouvelle commande `comparer --config … --pas N --graines 10` : pour chaque graine de 1 à N, fait tourner le même monde avec chacun des trois cerveaux et affiche un tableau :

```
cerveau       durée de vie moy. (s)   granules mangées / créature   survivantes à la fin
braitenberg   …                       …                             …
hasard        …                       …                             …
immobile      …                       …                             …
```

  (moyennes sur toutes les graines ; les créatures encore vivantes à la fin comptent avec leur âge actuel). Les simulations sont indépendantes : elles **peuvent** tourner en parallèle sur plusieurs cœurs, une simulation par fil, puisque chacune reste déterministe. Ajouter `rayon` à l'atelier pour cela, et le noter dans `DECISIONS.md`.

### 4.11 Pont Unity

Aucun changement d'interface. Les tests FFI doivent continuer de passer.

## 5. Tests

Tests minimum :

- **Énergie entière** : additions et conversions décimal ↔ millièmes, arrondis.
- **Invariant** : sur 100 000 pas de `config/comparaison.toml` avec créatures `braitenberg`, `granules + créatures + réservoir == energie_totale_max` exactement à chaque pas, et au moins une mort et une carcasse surviennent pendant le test.
- **Perception** : une granule devant à gauche donne `œil gauche > œil droit` ; une granule derrière ou hors de portée donne 0 ; l'intensité est dans `[0, 1]`.
- **Braitenberg** : une créature seule, une seule granule placée à 10 u devant-gauche ; en moins de 300 pas, elle l'a mangée.
- **Mouvement** : commandes égales → trajectoire droite ; commande droite > gauche → la créature tourne vers la gauche.
- **Repas** : une granule dans la bouche est mangée et transfère exactement son énergie ; une créature à `energie_max` ne mange pas ; deux créatures ne mangent jamais la même granule.
- **Dépense et mort** : une créature `immobile` sans nourriture meurt après environ `energie_initiale / (cout_base + 2 × cout_oeil)` secondes ; sa carcasse contient `energie_par_granule × k` et le réservoir récupère le reliquat.
- **Retraits groupés** : après un pas où plusieurs granules sont mangées, les `Vec` restent triés par identifiant et la grille ne contient plus les granules mangées.
- **Déterminisme** : même graine, même empreinte après 20 000 pas avec 20 créatures et 100 billes.
- **Comparaison** (test plus long, peut être marqué `#[ignore]` et lancé à part) : sur 10 graines de `config/comparaison.toml`, la durée de vie moyenne `braitenberg` est au moins **2 fois** celle de `hasard`.

## 6. Performances

Mesurer en release, un seul fil, `config/comparaison.toml` avec 20, 200 et 1 000 créatures `braitenberg`, et noter les vitesses dans `docs/DECISIONS.md`. Pas d'objectif chiffré à cette étape, mais signaler tout effondrement par rapport à l'étape 2.

## 7. Documents à mettre à jour

- `docs/SPEC.md` : section « Étape 3 » (cycle fermé de l'énergie et invariant, corps, perception, cerveau, mouvement, repas, mort, carcasse, ordre d'un pas).
- `docs/GLOSSAIRE.md` : **Réservoir**, **Carcasse**, **Cerveau de Braitenberg**, **Canal de perception**, **Biais**, **Bouche**, **Œil**, **Déplaceur** (préciser l'existant si besoin).
- `docs/DECISIONS.md` : énergie en millièmes, retraits groupés, valeurs de `comparaison.toml`, parallélisme de `comparer`, nouvelles empreintes de référence, performances.
- `README.md` : options `--cerveau` et `--creatures`, commande `comparer`.

## 8. Définition de « terminé »

- [ ] Préalables faits dans un commit séparé : énergie en millièmes, retraits groupés, tests de l'étape 2 adaptés.
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI.
- [ ] L'invariant de l'énergie tient exactement à chaque pas sur 100 000 pas, morts et carcasses comprises.
- [ ] `genofauna-lab comparer --config config/comparaison.toml --pas 30000 --graines 10` affiche le tableau, et la durée de vie moyenne `braitenberg` est au moins 2 fois celle de `hasard`.
- [ ] `genofauna-lab determinisme` affiche « Déterministe : oui » avec 20 créatures.
- [ ] Performances notées dans `docs/DECISIONS.md`.
- [ ] Documents mis à jour (SPEC, GLOSSAIRE, DECISIONS, README).
- [ ] Rapport de preuves `PREUVES-ETAPE-3.md`, au même format que les précédents, avec le tableau de `comparer`.

## 9. Hors périmètre

- Génome, mutations, reproduction, neurones cachés (étape 5).
- Prédateur et canaux `proie` / `predateur` (étape 5).
- Affichage dans Unity et fichier de rejeu (étape 4).
- États internes, apprentissage (étape 6).
