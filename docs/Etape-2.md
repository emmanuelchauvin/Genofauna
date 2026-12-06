# Genofauna — Étape 2 : Monde 2D minimal

Document destiné à l'outil de codage. Version : 6 décembre 2026.
Prérequis : étape 1 terminée (commit `e185fc2`).

## 1. Objectif

Un monde 2D qui tourne seul, sans créatures : de la nourriture qui apparaît dans une limite d'énergie, une physique simplifiée, des collisions et une recherche de voisins efficace. C'est le sol sur lequel marcheront les créatures de l'étape 3.

**Démo de fin** : `genofauna-lab run` fait tourner 100 000 pas d'un monde avec nourriture et billes d'essai, affiche des statistiques régulières et une vitesse en pas par seconde qui a enfin un sens. Deux exécutions avec la même graine donnent exactement le même état final.

## 2. Préalables (à faire en premier, commit séparé)

1. **Passer Unity sur une version LTS.** Installer la dernière version Unity 6 étiquetée LTS dans Unity Hub, recréer ou migrer `unity/GenofaunaViewer` (la scène `Main` se régénère par le menu `Genofauna > Créer la scène Main`), vérifier que la démo de l'étape 1 affiche toujours « Genofauna x.y.z / 100 pas ». Mettre à jour `docs/DECISIONS.md` (l'écart 5.2 est levé).
2. **Nettoyer la liste des scènes du build** : retirer l'entrée orpheline `Assets/Scenes/SampleScene.unity`.

## 3. Unités et conventions

- Distances en **unités de monde** (u). Ordre de grandeur : une future créature aura un rayon de 1 à 2 u, une granule 0,5 u.
- Temps en **secondes simulées**. Un pas dure `pas_de_temps` (1/30 s par défaut).
- Angles en **radians**, 0 = vers +x, sens trigonométrique.
- Repère : origine en bas à gauche, monde de `[0, largeur] × [0, hauteur]`.
- Nombres flottants : `f32` partout dans la simulation.

## 4. Spécifications

### 4.1 Vecteur 2D

Module `geometrie` dans `genofauna-core` : un type `Vec2 { x: f32, y: f32 }` écrit maison (addition, soustraction, multiplication par un scalaire, produit scalaire, norme, norme au carré, normalisation sûre qui renvoie zéro pour un vecteur nul, rotation, construction depuis un angle). Pas de dépendance externe pour ça.

### 4.2 Configuration (extension de `ConfigMonde`)

Ajouter les champs suivants, avec valeurs par défaut, et les reporter dans `config/monde-defaut.toml` :

| Champ | Type | Défaut | Rôle |
| --- | --- | --- | --- |
| `energie_par_granule` | f32 | 10.0 | Énergie contenue dans une granule |
| `granules_initiales` | u32 | 200 | Granules posées au démarrage |
| `rayon_granule` | f32 | 0.5 | Rayon d'une granule |
| `frottement` | f32 | 2.0 | Amortissement de la vitesse (par seconde) |
| `frottement_angulaire` | f32 | 4.0 | Amortissement de la rotation (par seconde) |
| `restitution_murs` | f32 | 0.3 | Rebond contre les murs (0 = aucun, 1 = parfait) |
| `taille_cellule_grille` | f32 | 4.0 | Taille d'une cellule de la grille spatiale |
| `billes_essai` | u32 | 0 | Billes mobiles d'essai (voir 4.6) |

Valider la configuration au chargement (largeur et hauteur positives, pas de temps positif, `energie_par_granule` > 0, etc.) avec des messages d'erreur clairs en français.

### 4.3 Entités

- Chaque entité a un **identifiant** `u64` unique, attribué dans l'ordre de création et jamais réutilisé.
- Types d'entités à cette étape : `Granule` et `BilleEssai`.
- Stockage : des `Vec` dans `Monde`, sans `HashMap`. Une suppression ne doit pas rendre la simulation non déterministe (un `swap_remove` est acceptable puisqu'il est lui-même déterministe).

### 4.4 Corps physique

Structure `CorpsPhysique` : `position: Vec2`, `vitesse: Vec2`, `orientation: f32`, `vitesse_angulaire: f32`, `masse: f32`, `rayon: f32`, plus des accumulateurs `force: Vec2` et `couple: f32` remis à zéro à chaque pas.

Intégration à chaque pas (Euler semi-implicite), pour `dt = pas_de_temps` :

1. `vitesse += force / masse × dt`
2. `vitesse ×= max(0, 1 − frottement × dt)`
3. `position += vitesse × dt`
4. Même chose pour la rotation avec `couple`, `vitesse_angulaire`, `frottement_angulaire` (moment d'inertie simplifié : `masse × rayon² / 2`).
5. Remise à zéro de `force` et `couple`.

Les granules sont immobiles : elles n'ont pas de corps mobile, seulement une position et un rayon.

### 4.5 Collisions

- **Murs** : un corps qui sort du monde est replacé à l'intérieur (en tenant compte de son rayon), et la composante de vitesse perpendiculaire au mur est inversée et multipliée par `restitution_murs`.
- **Corps contre corps** (billes entre elles, futures créatures) : collision cercle-cercle. En cas de chevauchement, séparer les deux corps en proportion inverse de leur masse, et annuler la vitesse relative qui les rapproche (choc mou). Traiter chaque paire une seule fois, dans un ordre déterministe (identifiant le plus petit d'abord).
- Les granules ne bloquent pas les corps (elles seront mangées à l'étape 3) ; elles ne se chevauchent pas entre elles à l'apparition (voir 4.7).

### 4.6 Billes d'essai

Entités mobiles sans cerveau, qui servent uniquement à tester la physique, les collisions et les performances avant l'arrivée des créatures.

- Rayon 1 u, masse 1.
- À chaque pas, chaque bille reçoit une petite force aléatoire (tirée avec son propre sous-générateur `rng::deriver(graine, identifiant)`), d'intensité configurable par une constante dans le code.
- Elles ne consomment ni ne produisent d'énergie.

### 4.7 Nourriture et énergie

- **Budget d'énergie** : la somme de l'énergie de toutes les granules ne dépasse jamais `energie_totale_max`. (À l'étape 3, l'énergie des créatures entrera dans ce même budget.)
- **Démarrage** : poser `granules_initiales` granules, dans la limite du budget.
- **Repousse** : un accumulateur reçoit `debit_nourriture × dt` à chaque pas. Tant qu'il dépasse 1 et que le budget le permet, on crée une granule et on retire 1 à l'accumulateur. Si le budget est plein, l'accumulateur est plafonné à 1 (pas de rafale de repousse plus tard).
- **Position** : tirée uniformément dans le monde, à distance `rayon_granule` des murs. Si elle chevauche une granule existante, faire jusqu'à 10 nouveaux tirages ; au-delà, abandonner cette granule pour ce pas.
- Fonction `Monde::retirer_granule(id) -> Option<f32>` qui supprime une granule et renvoie son énergie (servira aux créatures de l'étape 3 ; testée dès maintenant).

### 4.8 Grille spatiale

Module `grille` : une grille uniforme de cellules de taille `taille_cellule_grille`, reconstruite à chaque pas pour les corps mobiles, et mise à jour à chaque ajout ou retrait pour les granules.

Requête : `voisins(position, rayon) -> Vec<Identifiant>` renvoie toutes les entités dont le cercle touche le disque de recherche, **triées par identifiant** (déterminisme).

La détection des collisions entre corps utilise cette grille, jamais une double boucle sur tous les corps.

### 4.9 Ordre d'un pas

`Monde::pas()` exécute toujours, dans cet ordre :

1. Repousse de la nourriture.
2. Forces (billes d'essai ; plus tard, les créatures).
3. Intégration des corps.
4. Collisions avec les murs.
5. Reconstruction de la grille des corps mobiles.
6. Collisions entre corps.
7. Incrément du compteur de pas.

Documenter cet ordre dans `docs/SPEC.md` : il fait partie des règles du monde.

### 4.10 Statistiques et empreinte

- `Monde::statistiques() -> Statistiques` : numéro de pas, temps simulé, nombre de granules, énergie dans les granules, énergie totale, budget restant, nombre de billes, énergie cinétique totale des billes.
- `Monde::empreinte() -> u64` : une empreinte déterministe de tout l'état (FNV-1a écrit maison sur les octets des champs, `f32::to_bits` pour les flottants, entités parcourues par identifiant). Deux mondes identiques ont la même empreinte, sur la même machine.

### 4.11 Atelier `genofauna-lab`

Étendre la commande `run` :

- `--graine N` : remplace la graine de la configuration.
- `--billes N` : remplace `billes_essai`.
- `--rapport N` : affiche une ligne de statistiques tous les N pas (défaut 10 000).
- `--csv chemin` : écrit les statistiques dans un fichier CSV (une ligne par rapport).
- À la fin : nombre de pas, temps réel, vitesse en pas par seconde, empreinte finale.

Nouvelle commande :

- `genofauna-lab determinisme --config … --pas N` : lance deux fois la même simulation et compare les empreintes. Affiche « Déterministe : oui » (code 0) ou « Déterministe : NON » avec le premier pas où elles divergent (code 1). Pour trouver ce pas, comparer les empreintes à chaque rapport.

### 4.12 Pont Unity

Aucun changement d'interface requis à cette étape. Vérifier seulement que les fonctions existantes compilent et passent leurs tests avec le nouveau `Monde`. (`gf_monde_creer` utilise la configuration par défaut, qui contient maintenant des granules.)

## 5. Tests

Tests minimum :

- `Vec2` : opérations de base, normalisation d'un vecteur nul.
- Configuration : la configuration par défaut est valide ; une largeur négative est refusée avec un message clair.
- Intégration : un corps sans force ralentit et finit quasi immobile ; une force constante fait accélérer dans la bonne direction.
- Murs : un corps lancé vers un mur reste dans le monde et repart avec une vitesse réduite selon `restitution_murs`.
- Collisions : deux billes lancées l'une vers l'autre ne se chevauchent plus après le choc ; la quantité de mouvement totale ne croît pas.
- Grille : sur 1 000 positions aléatoires, `voisins()` renvoie exactement le même ensemble qu'une recherche brute, dans le même ordre.
- Énergie : sur 100 000 pas, l'énergie des granules ne dépasse jamais `energie_totale_max` (vérifié à chaque pas dans le test).
- Repousse : avec un budget vide au départ et un débit de 5 granules par seconde, le nombre de granules après 30 s simulées est d'environ 150 (± une marge raisonnable), tant que le budget n'est pas atteint.
- `retirer_granule` : renvoie l'énergie, libère du budget, et la granule n'apparaît plus dans la grille.
- Déterminisme : deux mondes de même graine ont la même empreinte après 10 000 pas avec 200 billes ; deux graines différentes donnent des empreintes différentes.

## 6. Performances

- Mesurer, en compilation release, la vitesse pour trois scénarios et les noter dans `docs/DECISIONS.md` (avec le processeur utilisé) :
  1. Configuration par défaut, 0 bille.
  2. 500 billes.
  3. 2 000 billes.
- Objectif indicatif : au moins 10 000 pas par seconde avec 500 billes. Si ce n'est pas atteint, ne pas optimiser au hasard : profiler, noter le résultat et en parler avant de changer l'architecture.
- Pas de parallélisme à l'intérieur d'un monde (le déterminisme passe d'abord).

## 7. Documents à mettre à jour

- `docs/SPEC.md` : remplir la section « Étape 2 » (unités, physique, collisions, nourriture, budget d'énergie, ordre d'un pas).
- `docs/GLOSSAIRE.md` : ajouter **Bille d'essai**, **Corps physique**, **Grille spatiale**, **Budget d'énergie**, **Empreinte**, **Repousse**.
- `docs/DECISIONS.md` : une ligne par choix notable, plus les mesures de performances.
- `README.md` : nouvelles options de `run` et commande `determinisme`.

## 8. Définition de « terminé »

- [ ] Préalables faits : Unity en version LTS, démo de l'étape 1 toujours fonctionnelle, scène orpheline retirée.
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI.
- [ ] `genofauna-lab run --config config/monde-defaut.toml --pas 100000 --billes 500` affiche des rapports réguliers, la vitesse et l'empreinte finale.
- [ ] `genofauna-lab determinisme --config config/monde-defaut.toml --pas 100000` affiche « Déterministe : oui ».
- [ ] L'énergie des granules ne dépasse jamais le budget (test dédié).
- [ ] Les mesures de performances des trois scénarios sont notées dans `docs/DECISIONS.md`.
- [ ] Documents mis à jour (SPEC, GLOSSAIRE, DECISIONS, README).
- [ ] Un rapport de preuves `PREUVES-ETAPE-2.md`, au même format que celui de l'étape 1.

## 9. Hors périmètre

- Créatures, perception, cerveau, génome, manger (seule `retirer_granule` est prête).
- Affichage du monde dans Unity et fichier de rejeu (étape 4).
- Parallélisme, optimisations SIMD, GPU.
