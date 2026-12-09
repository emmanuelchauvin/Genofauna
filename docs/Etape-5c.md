# Genofauna — Étape 5c : Climat et refuges (gradient nord-sud de nourriture)

Document destiné à l'outil de codage. Version : 9 décembre 2026, validée par le porteur du projet (g = 0,8, trois bandes, plan du §11).
Prérequis : étape 5b close (`docs/PREUVES-ETAPE-5b.md`).

## 1. Objectif

À l'étape 5b, les proies ont appris à fuir, mais proies et prédateurs n'ont jamais coexisté : dans un monde homogène, les prédateurs vident les proies d'une région puis s'éteignent (Gause, Huffaker). L'étape 5c rend le monde **inégal** pour voir si cela change le résultat.

Idée du porteur du projet (9 décembre 2026) : des **zones climatiques**. Le nord est froid et pauvre : la nourriture y est rare. Le sud est tropical : elle y est plus abondante. Deux questions :

1. **Refuge** : le nord pauvre, où un prédateur ne trouve pas assez de proies pour vivre, sert-il de réserve aux proies, qui recolonisent ensuite le sud ? Si oui, proies et prédateurs coexistent.
2. **Spécialisation** : les créatures du nord et du sud deviennent-elles différentes (taille, yeux, régime) ?

**Une seule variable** : la répartition de la nourriture. La quantité totale (débit, énergie) ne change pas, seule sa répartition change. Le coût du froid (règle de Bergmann) et les obstacles (Huffaker) sont hors périmètre ; ils ne viendront que si le gradient ne suffit pas, sur décision du porteur du projet.

**Démo de fin** : le protocole amorcé de l'étape 5b, rejoué dans un monde à gradient, comparé au neuvième passage de la 5b (même monde, sans gradient). Résultat rapporté, réussi ou non.

## 2. Le gradient (règle du monde)

### 2.1 Repère

L'origine est en bas à gauche (`SPEC.md`, étape 2). **Le nord est en haut** (`y = hauteur`), **le sud en bas** (`y = 0`).

### 2.2 Paramètre

Nouveau champ de configuration du monde : `gradient_nord_sud`, nombre dans [0 ; 1[, défaut **0** (monde homogène, comme avant).

La densité de nourriture varie en ligne droite avec `y` : relative à la moyenne, elle vaut `1 + g` au sud et `1 − g` au nord, et 1 au milieu. La moyenne reste 1 : le monde reçoit autant de nourriture qu'avant, mais pas au même endroit.

Valeur proposée pour la démo : **g = 0,8**. Le nord reçoit alors 0,2 fois la densité moyenne, le sud 1,8 fois : neuf fois plus de nourriture au sud qu'au nord.

### 2.3 Tirage de la position

Concerne les granules qui naissent du réservoir : granules initiales et repousse. **Pas les granules de carcasse**, qui tombent là où la créature est morte.

- `x` : tiré comme aujourd'hui (uniforme entre les marges).
- `y` : un seul nombre `u` uniforme dans [0 ; 1[ (un seul tirage, comme aujourd'hui), puis inversion de la fonction de répartition. Avec `t = (y − marge) / (hauteur − 2 × marge)` dans [0 ; 1] et une densité proportionnelle à `1 + g × (1 − 2t)` :
  `t = ((1 + g) − √((1 + g)² − 4 g u)) / (2 g)`.
- Si `g = 0`, on garde exactement le code actuel (pas de division par zéro, même suite de tirages) : **les empreintes des étapes précédentes sont inchangées**.
- Le reste ne change pas : pas de chevauchement, 1 + 10 tirages au plus.

Tout tirage passe par le générateur du monde (module `rng`).

### 2.4 Validation

`gradient_nord_sud` hors de [0 ; 1[ est une erreur de configuration (message en français, comme les autres champs).

## 3. Mesures

### 3.1 Bandes

Le monde est découpé en **trois bandes** de même hauteur : **nord** (tiers du haut), **milieu**, **sud** (tiers du bas). Une créature appartient à la bande de son centre.

### 3.2 Colonnes de `stats.csv`

Toujours écrites (à gradient nul aussi, pour garder un seul format) : pour chaque bande et chaque classe (herbivores, carnivores ; les omnivores sont rares) :

- population ;
- rayon moyen ;
- nombre moyen de paires d'yeux ;
- régime moyen.

Plus, pour chaque bande, le nombre de granules présentes. Les colonnes existantes ne changent pas.

### 3.3 Courbes

`scripts/courbes-evolution.py` trace aussi la population par bande et par classe, et le rayon moyen par bande.

## 4. Protocoles et configuration

### 4.1 Configuration

Nouveau fichier `config/climat.toml` : `config/predation.toml` du neuvième passage de la 5b (100 × 100, débit 20, énergie 120 000), avec `gradient_nord_sud = 0.8`. **Rien d'autre ne change**, pour que la comparaison avec le neuvième passage porte sur le seul gradient.

### 4.2 Protocole amorcé (critère)

```
genofauna-lab evoluer --config config/climat.toml --duree 72000 --repliques 8 \
  --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 \
  --sortie target/climat-amorce
```

Même protocole que la 5b : plancher des prédateurs jusqu'à la 8e heure, puis plus d'aide. Durée de calcul attendue : environ 20 min.

### 4.3 Protocole spontané (exploratoire)

```
genofauna-lab evoluer --config config/climat.toml --duree 72000 --repliques 8 --sortie target/climat-spontane
```

Durée de calcul attendue : environ 35 min. Sert surtout à la question de la spécialisation sans prédateurs amorcés.

## 5. Tests

- Gradient nul : empreintes de référence des étapes précédentes inchangées (tests existants).
- Gradient 0,8 : sur un grand nombre de granules posées, la part dans chaque tiers est proche de la théorie, à une tolérance près : la densité moyenne d'un tiers vaut `1 + 2g/3` au sud et `1 − 2g/3` au nord, soit environ 51 % au sud, 33 % au milieu et 16 % au nord pour g = 0,8.
- Toutes les granules restent à `rayon_granule` des murs, sans chevauchement.
- Invariant du cycle fermé de l'énergie exact avec gradient.
- Déterminisme : même graine, même empreinte, avec gradient.
- Configuration : `gradient_nord_sud` négatif ou ≥ 1 refusé.
- `stats.csv` : colonnes par bande présentes ; populations par bande dont la somme égale la population de la classe.

## 6. Démo et critères

### 6.1 Protocole amorcé (critère)

Sur au moins **6 répliques sur 8** : **coexistence** au sens de la 5b (à la fin des 20 h, il reste des carnivores et des herbivores, sans réensemencement de prédateurs après la 8e heure).

Comparaison obligatoire avec le neuvième passage de la 5b (0 sur 8, survie de 5 à 62 min après le plancher).

### 6.2 Ce qu'on veut voir (rapporté, sans seuil)

- **Refuge** : où vivent les proies et les prédateurs au fil des heures ; les proies du nord survivent-elles aux effondrements du sud, puis recolonisent-elles ?
- **Spécialisation** : à la fin, rayon, yeux et régime moyens diffèrent-ils entre le nord et le sud, plus que dans le monde sans gradient ? Le brassage peut tout effacer : le rapporter tel quel.
- Capture dans la visionneuse : la différence de densité de granules entre le nord et le sud, et une scène de chasse.

Si la coexistence n'est pas atteinte, **ne pas changer de règle sans accord** : formuler des hypothèses et proposer la suite (gradient plus fort, coût du froid, obstacles) au porteur du projet.

## 7. Rejeu et visionneuse

Aucun changement de format ni de code Unity : la densité de granules suffit à voir le gradient. Les défauts d'affichage notés à la clôture de la 5b (cône hors du monde, barre de lecture sur le bas du monde) ne font pas partie de cette étape.

## 8. Documents à mettre à jour

- `docs/SPEC.md` : section « Étape 5c » (gradient, tirage, bandes).
- `docs/GLOSSAIRE.md` : **Gradient nord-sud**, **Bande** (nord, milieu, sud), **Refuge**.
- `docs/DECISIONS.md` : valeur de g, découpage en trois bandes, résultats.
- `README.md` : `gradient_nord_sud`, `config/climat.toml`, colonnes par bande.

## 9. Définition de « terminé »

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI.
- [ ] Empreintes des étapes précédentes inchangées à gradient nul.
- [ ] Répartition des granules conforme à la théorie (test).
- [ ] Invariant du cycle fermé exact avec gradient.
- [ ] Protocole amorcé : résultat rapporté, critère atteint ou non, comparé au neuvième passage de la 5b.
- [ ] Protocole spontané : résultat rapporté.
- [ ] Documents mis à jour.
- [ ] Rapport `PREUVES-ETAPE-5c.md` avec courbes par bande et captures.

## 10. Hors périmètre

- Coût du froid ou toute autre règle qui dépend de la latitude.
- Obstacles, murs intérieurs, passages étroits.
- Gradient est-ouest, saisons, gradient qui change dans le temps.
- Changement du format de rejeu ou de la visionneuse.

## 11. Plan des commits

Un commit à la fois, chacun vérifié (`fmt`, `clippy`, tests) avant le suivant.

1. **Cœur : le gradient** (environ 30 min). `gradient_nord_sud` dans la configuration, tirage du §2.3, validation, tests du §5 (sauf `stats.csv`), `SPEC.md`, `GLOSSAIRE.md`, `DECISIONS.md`.
2. **Atelier : mesures par bande** (environ 30 min). Colonnes du §3.2, courbes du §3.3, `config/climat.toml`, `README.md`, tests de `stats.csv`.
3. **Démo** (environ 1 h, dont 55 min de calcul). Les deux protocoles, courbes, rapport `PREUVES-ETAPE-5c.md`, comparaison avec le neuvième passage de la 5b ; captures par le porteur du projet ensuite.
