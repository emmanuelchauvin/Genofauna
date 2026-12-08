# Genofauna — Étape 5b : La mâchoire (prédation émergente)

Document destiné à l'outil de codage. Version : 8 décembre 2026.
Prérequis : étape 5a terminée.

## 1. Objectif

Donner à l'évolution la possibilité d'inventer la prédation. Il n'y a pas d'espèce « prédateur » définie d'avance : n'importe quel génome peut acquérir par mutation un organe **mâchoire** et un **régime alimentaire** plus ou moins carnivore. Si chasser devient rentable, des prédateurs apparaîtront ; les proies devront alors apprendre à les voir et à fuir.

Décision du porteur du projet (8 décembre 2026) : prédation **émergente** (option B), plutôt qu'une seconde espèce définie d'avance. C'est l'esprit du pion « tueur » du jeu Génétique.

Ce choix est risqué : la prédation peut ne jamais émerger, ou tout dévorer. L'étape est donc construite pour :

- ouvrir un **chemin progressif** vers la prédation, où chaque petit pas peut être rentable ;
- mesurer avec deux protocoles : **spontané** (personne n'aide) et **amorcé** (on dépose quelques prédateurs faits à la main pour tester la coexistence, même si l'émergence spontanée échoue).

**Démo de fin** : dans le protocole amorcé, proies et prédateurs coexistent durablement et les proies évoluées fuient mieux que leurs ancêtres. Le protocole spontané est rapporté tel quel, réussi ou non.

## 2. Préalables (commit séparé)

### 2.1 Une mesure qui ne sature plus

À l'étape 5a, les créatures évoluées survivaient presque toutes jusqu'à la fin des 1 000 s de `comparer` : la mesure était plafonnée. Créer `config/comparaison-dure.toml`, un monde où la nourriture est plus rare (par exemple `debit_nourriture` divisé par 3), et ajouter à `comparer` l'option `--duree` en secondes simulées. Objectif : avec 3 600 s, les meilleurs génomes de l'étape 5a ne doivent plus survivre en majorité. Noter les valeurs retenues dans `DECISIONS.md`, et refaire le tableau de l'étape 5a dans ces conditions comme nouvelle référence.

### 2.2 Le plancher par classe

Le réensemencement (plancher) ne doit pas fabriquer artificiellement des prédateurs. Dans les statistiques, compter les réensemencements par classe (§5.4). Dans le protocole spontané, le plancher ne puise que dans les génomes de départ et dans l'archive des herbivores.

## 3. La mâchoire et le régime

### 3.1 Nouveaux gènes

| Gène | Bornes | Rôle |
| --- | --- | --- |
| `machoire` | absente, ou présente avec une `taille` de 0,2 à 1,0 | Organe à l'avant, à côté de la bouche |
| `regime` | 0,0 à 1,0 | 0 = herbivore pur, 1 = carnivore pur |

Le génome de départ (§3.5 de l'étape 5a) n'a **pas** de mâchoire et a `regime = 0`.

### 3.2 La digestion

Le régime fixe le **rendement** de ce que la créature mange :

- énergie tirée d'une granule : `energie × (1 − regime)` ;
- énergie tirée d'une granule de **carcasse** (charognes, depuis la décision du porteur du projet du 2026-12-08, voir `DECISIONS.md`) : `energie × ((1 − regime) + regime × rendement_predation)`, comme une plante pour la part herbivore et comme de la viande pour la part carnivore ; réglage `carcasse_comme_viande` (vrai par défaut) ;
- énergie tirée d'une proie : `energie × regime × rendement_predation` (défaut `rendement_predation = 0,7` à l'origine, **0,9** depuis la décision du porteur du projet du 2026-12-08, voir `DECISIONS.md`).

L'énergie non assimilée retourne au **réservoir** : le cycle fermé reste exact. La perte de 30 % sur la viande reproduit la perte d'énergie à chaque niveau de la chaîne alimentaire ; elle limite naturellement le nombre de prédateurs qu'un monde peut nourrir.

Un herbivore pur ne gagne rien à mordre ; un carnivore pur ne gagne rien aux granules. Entre les deux, un omnivore tire un peu de chaque. C'est ce **chemin progressif** qui rend l'émergence possible : une petite mutation de `regime` ne coûte presque rien, et peut rapporter un peu.

### 3.3 La morsure

- La morsure est **automatique**, comme le repas : si une créature munie d'une mâchoire touche une autre créature **par l'avant**, elle mord. « Par l'avant » : le point de la mâchoire (à l'avant du corps, comme la bouche) est à moins de `rayon_cible + portee_machoire` du centre de la cible (`portee_machoire` défaut 0,3).
- **On ne mord pas plus gros que soi** : la morsure n'a lieu que si `rayon_cible ≤ rayon_mordeur × rapport_taille_max` (défaut 1,0 à l'origine, **0,8** depuis la décision du porteur du projet du 2026-12-08, voir `DECISIONS.md`). Être gros protège.
- Une morsure retire à la victime `force_morsure × taille × dt` de son énergie disponible (défaut `force_morsure = 40` par seconde à l'origine, **300** depuis la décision du porteur du projet du 2026-12-08, voir `DECISIONS.md`). Le mordeur en assimile une part selon §3.2 ; le reste va au réservoir.
- Si l'énergie disponible de la victime tombe à zéro, elle meurt **tuée**. Son énergie du corps est alors mangée par le mordeur (même rendement) ; ce que le mordeur ne peut pas absorber (au-delà d'`energie_max`) devient une carcasse de granules, comme une mort naturelle.
- Plusieurs mordeurs peuvent mordre la même victime dans le même pas : ordre déterministe par identifiant croissant des mordeurs.
- Le cannibalisme est permis : aucune reconnaissance de parenté à cette étape.

### 3.4 Le prix de la mâchoire

- Métabolisme supplémentaire : `cout_machoire × taille` par seconde (défaut `cout_machoire = 0,3` à l'origine, **0,1** depuis la décision du porteur du projet du 2026-12-08, voir `DECISIONS.md`).
- La mâchoire est **visible** : sa présence et sa taille sont perçues par les autres (§4). L'apparence trahit les capacités, comme prévu dans la fiche projet.

### 3.5 Mutations

| Mutation | Probabilité par défaut |
| --- | --- |
| Ajouter une mâchoire (taille tirée dans les bornes) | 0,01 par génome |
| Retirer la mâchoire | 0,01 par génome |
| Perturber `taille` | 0,1, bruit de 5 % de l'étendue |
| Perturber `regime` | 0,1, bruit gaussien d'écart-type 0,05, borné |

## 4. Perception : deux nouveaux canaux

Chaque œil a désormais **trois canaux**, calculés comme le canal `nourriture` (maximum de `proximite × alignement`) :

| Canal | Ce qui est vu |
| --- | --- |
| `nourriture` | Les granules |
| `petite_creature` | Les créatures que **je** pourrais mordre si j'avais une mâchoire : rayon ≤ le mien × `rapport_taille_max` |
| `danger` | Les créatures **munies d'une mâchoire** qui pourraient **me** mordre : mon rayon ≤ le leur × `rapport_taille_max` |

Chaque canal ajoute un neurone d'entrée par œil, sans câble au départ. Les génomes de l'étape 5a doivent rester chargeables : leurs nouvelles entrées sont simplement non câblées.

Coût : chaque canal supplémentaire augmente le coût de l'œil de 20 % (`cout_canal = 0,2`). Tous les yeux ont les trois canaux ; le coût est donc le même pour tous, mais il est explicite et réglable.

## 5. Protocoles, configuration et atelier

### 5.1 Configuration

Nouvelle section `[predation]` : `rendement_predation`, `force_morsure`, `portee_machoire`, `rapport_taille_max`, `cout_machoire`, `cout_canal`, probabilités de mutation du §3.5, et `actif` (défaut `false`, pour que les mondes des étapes précédentes restent inchangés et gardent leurs empreintes).

Nouveau fichier `config/predation.toml` : celui de l'étape 5a (`evolution.toml`) avec `[predation] actif = true`. Ajuster si besoin, en notant chaque ajustement et sa raison dans `DECISIONS.md`.

### 5.2 Protocole spontané

```
genofauna-lab evoluer --config config/predation.toml --duree 72000 --repliques 8 --sortie target/pred-spontane
```

20 h simulées. Population de départ : le génome de départ de l'étape 5a, sans mâchoire, `regime = 0`. Personne n'aide.

### 5.3 Protocole amorcé

Écrire à la main un **génome de prédateur** `genomes/predateur-amorce.json` : mâchoire de taille 0,6, `regime = 0,9` (**0,7** depuis la décision du porteur du projet du 2026-12-08), rayon 1,5 (1,3 un temps, puis de nouveau 1,5 sur décision du porteur du projet du 2026-12-08 ; plus gros que les proies évoluées de l'étape 5a), câblage croisé de Braitenberg sur le canal `petite_creature` (il fonce sur les créatures plus petites que lui).

```
genofauna-lab evoluer --config config/predation.toml --duree 72000 --repliques 8 \
    --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 \
    --sortie target/pred-amorce
```

- Population de départ : 90 proies et 10 prédateurs à l'origine, **95 proies et 5 prédateurs** depuis la décision du porteur du projet du 2026-12-08 (voir `DECISIONS.md`).
- Nouvelle option `--population-depart fichier.json:N` (répétable) : la population de départ est faite de N clones de chaque génome donné.
- `genomes/proies-5a.json` : le meilleur génome de la réplique 4 de l'étape 5a, converti au nouveau format (sans mâchoire, nouveaux canaux non câblés).
- Après la première heure simulée (**les 8 premières heures** depuis les décisions du porteur du projet du 2026-12-08 ; 4 h un temps), aucun réensemencement de prédateur : s'ils disparaissent, ils disparaissent.

### 5.4 Classes et statistiques

Une créature est classée, pour les statistiques seulement (la simulation n'en tient aucun compte) :

- **herbivore** : pas de mâchoire, ou `regime < 0,3` ;
- **omnivore** : mâchoire et `0,3 ≤ regime < 0,7` ;
- **carnivore** : mâchoire et `regime ≥ 0,7`.

Ajouter à `stats.csv`, par classe : population, rayon moyen, taille moyenne de mâchoire ; et pour tout le monde : `regime` moyen et sa répartition (10 tranches de 0,1), nombre de morsures, morts par famine, morts tuées, énergie passée par la prédation.

### 5.5 Commande `fuite`

Mesure la capacité d'une proie à échapper à un prédateur **figé** :

```
genofauna-lab fuite --config config/fuite.toml --proie proie.json --predateur predateur.json --graines 10 --duree 1800
```

20 clones de la proie et 3 clones du prédateur, sans reproduction ni mutation. Affiche la durée de vie moyenne des proies et la part tuée par le prédateur. Le prédateur de référence est `genomes/predateur-amorce.json`.

### 5.6 Commande `tournoi` (course aux armements)

Pour une réplique, extrait le meilleur prédateur et la meilleure proie de chaque tranche de 4 h (fin des heures 4, 8, 12, 16, 20), puis fait affronter chaque proie à chaque prédateur avec `fuite`. Affiche une matrice : en ligne les proies par époque, en colonne les prédateurs par époque, dans chaque case la part de proies tuées.

Une course aux armements se voit ainsi : les proies récentes résistent mieux aux prédateurs anciens, et les prédateurs récents chassent mieux les proies anciennes.

## 6. Rejeu et visionneuse

- Format de rejeu version 3 : mâchoire et régime dans la description d'une créature ; trois canaux par œil ; nouveaux événements **morsure** (mordeur, victime, énergie) ; **cause de la mort** (famine ou tuée, et par qui).
- Visionneuse :
  - dessiner la mâchoire, proportionnelle à sa taille ;
  - nouveau mode de couleur **par régime** (vert = herbivore, jaune = omnivore, rouge = carnivore), en plus de l'énergie et de la lignée ;
  - un éclair bref au point de morsure ;
  - dans le panneau d'inspection : régime, mâchoire, classe, nombre de proies tuées ; les entrées du schéma du cerveau étiquetées par œil et par canal ;
  - courbes d'ensemble : population par classe.

## 7. Tests

- **Compatibilité** : avec `[predation] actif = false`, les empreintes des étapes 3 à 5a sont inchangées.
- **Cycle fermé** : l'invariant tient exactement à chaque pas sur 100 000 pas de `predation.toml` avec morsures, morts tuées, carcasses et naissances.
- **Digestion** : un herbivore pur tire 100 % d'une granule et 0 % d'une proie ; un carnivore pur l'inverse (au rendement près) ; le non-assimilé va exactement au réservoir.
- **Morsure** : pas de morsure par l'arrière ni sur plus gros ; une victime mordue jusqu'à zéro meurt tuée et son corps va au mordeur selon le rendement ; au-delà d'`energie_max`, le surplus devient carcasse.
- **Plusieurs mordeurs** : ordre déterministe, aucune énergie créée ou perdue.
- **Perception** : le canal `danger` voit une créature armée plus grosse, pas une non armée ni une plus petite ; le canal `petite_creature` voit l'inverse.
- **Génomes de l'étape 5a** : un génome au format précédent se charge et se comporte comme avant dans un monde sans prédation.
- **Mutations** : ajouter puis retirer la mâchoire garde le génome valide ; 10 000 mutations successives restent valides.
- **Déterminisme** : `evoluer` avec prédation donne les mêmes fichiers avec 1 ou 8 répliques.

## 8. Démo et critères

### 8.1 Protocole amorcé (critère du jalon 1)

Sur au moins **6 répliques sur 8** :

1. **Coexistence** : à la fin des 20 h, il reste des carnivores et des herbivores, sans réensemencement de prédateurs après la première heure (**après la 8e heure** depuis les décisions du porteur du projet du 2026-12-08, voir `DECISIONS.md`).
2. **Les proies apprennent à fuir** : `fuite` avec le prédateur de référence montre que la meilleure proie de la fin vit au moins **1,5 fois** plus longtemps que `genomes/proies-5a.json`.

Rapporter aussi la matrice de `tournoi` d'au moins deux répliques.

### 8.2 Protocole spontané (exploratoire)

Pas de critère imposé. Rapporter honnêtement, réplique par réplique :

- si des omnivores ou carnivores sont apparus, quand, et combien de temps ils ont tenu ;
- l'évolution du `regime` moyen et de sa répartition au fil des heures ;
- si des proies ont câblé leur canal `danger`.

Si la prédation n'émerge dans aucune réplique, **ne pas forcer les règles** : formuler des hypothèses (rendement trop faible, mâchoire trop chère, morsure trop faible, monde trop riche en granules) et les soumettre au porteur du projet.

### 8.3 Ce qu'on veut voir

Le rapport décrit, captures à l'appui : à quoi ressemblent les prédateurs évolués (taille, yeux, mâchoire, câblage) ; comment les proies réagissent au canal `danger` (fuite, demi-tour, autre chose) ; et si la taille des proies remonte au-dessus du rayon minimal, puisque être gros protège désormais.

## 9. Documents à mettre à jour

- `docs/SPEC.md` : section « Étape 5b » (mâchoire, régime, digestion, morsure, canaux, protocoles).
- `docs/GLOSSAIRE.md` : **Mâchoire**, **Régime**, **Rendement de prédation**, **Morsure**, **Canal danger**, **Canal petite créature**, **Herbivore / Omnivore / Carnivore**, **Protocole spontané**, **Protocole amorcé**, **Tournoi**.
- `docs/FORMAT-REJEU.md` : version 3.
- `docs/DECISIONS.md` : choix de l'option B, réglages, résultats.
- `README.md` : `[predation]`, `--population-depart`, `fuite`, `tournoi`, `comparer --duree`.

## 10. Définition de « terminé »

- [ ] Préalables faits dans un commit séparé : mesure non saturée, plancher par classe.
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI ; tests Unity verts.
- [ ] Empreintes des étapes précédentes inchangées sans prédation.
- [ ] Invariant du cycle fermé exact avec la prédation.
- [ ] Protocole amorcé : résultat rapporté, critères atteints ou non.
- [ ] Protocole spontané : résultat rapporté, réplique par réplique.
- [ ] Visionneuse : mâchoires, couleur par régime, morsures, classes.
- [ ] Documents mis à jour.
- [ ] Rapport `PREUVES-ETAPE-5b.md` avec courbes par classe, répartition du régime au fil des heures, matrices de `tournoi`, captures d'un prédateur et d'une proie en fuite.

## 11. Hors périmètre

- Reconnaissance de parenté, comportements de groupe.
- États internes (faim, peur) et apprentissage pendant la vie (étape 6).
- Reproduction sexuée (étape 8).
- Biomes et niches spatiales (à envisager plus tard pour la diversité).
