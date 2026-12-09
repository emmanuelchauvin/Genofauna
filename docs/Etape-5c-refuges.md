# Genofauna — Étape 5c, deuxième passage : les refuges (choix Z)

Document de cadrage, **à valider par le porteur du projet avant tout code**. Il complète `docs/Etape-5c.md` (premier passage : gradient nord-sud seul) et lève une partie de son §10 « Hors périmètre » (obstacles).

## 1. Objectif

Les deux passages précédents (`docs/PREUVES-ETAPE-5c.md` §3.1 et §3.3) montrent que les prédateurs s'éteignent toujours de la même façon : ils vident leur zone de chasse plus vite que les proies ne la repeuplent, puis meurent de faim dans le creux.

L'idée de Huffaker (1958) : si une partie des proies est **hors d'atteinte**, les prédateurs ne peuvent jamais les manger toutes. Ces proies protégées se reproduisent et débordent vers l'extérieur, où les prédateurs les attrapent. Les oscillations deviennent moins profondes, et c'est ce qui permet aux deux populations de durer.

On ajoute donc au monde des **fourrés** : des enclos dont les passages sont assez larges pour une petite proie et trop étroits pour un prédateur. On mesure ensuite si les prédateurs passent les creux. Comme toujours, une seule variable change : le monde reste celui de `config/climat.toml`, gradient compris.

## 2. Pourquoi un passage étroit suffit (sans règle nouvelle de prédation)

Les tailles déjà en vigueur font tout le travail :

- le gène `rayon` va de 1,0 à 2,5 (`RAYON_MIN`, `RAYON_MAX`) ; les proies-5a ont un rayon de 1,0 et le prédateur-amorce un rayon de 1,5 ;
- une créature ne peut mordre qu'une cible de rayon au plus 0,8 fois le sien (`rapport_taille_max`) ;
- donc, pour mordre la plus petite proie possible (rayon 1,0), un prédateur doit avoir un rayon d'au moins **1,25**, soit un diamètre d'au moins **2,5**.

Un passage de **2,3** de large laisse entrer toute créature de rayon au plus 1,15, et n'importe quel prédateur capable de mordre en reste dehors. Un petit carnivore pourrait entrer, mais il ne pourrait mordre personne à l'intérieur. **Le refuge est garanti par la géométrie seule.**

On obtient en plus un **compromis**, ce qui manquait au premier passage pour qu'une spécialisation apparaisse (hypothèse 2 du rapport) : une proie plus grosse que 1,15 perd l'accès aux fourrés, mais elle gagne le reste de ce que la taille apporte. C'est l'évolution qui choisira.

## 3. Les fourrés (règle du monde)

### 3.1 Forme

Un fourré est un enclos carré vu de dessus, défini par :

- son **centre** ;
- son **côté** (extérieur) ;
- l'**épaisseur** de ses murs ;
- la largeur de son **passage**.

Il y a un passage au milieu de chacun des quatre côtés. Le cœur le découpe en **8 obstacles rectangulaires** alignés sur les axes. Un seul objet géométrique, le rectangle, sert donc pour les collisions et pour les tests.

### 3.2 Effets des obstacles

| Sur | Effet |
| --- | --- |
| Corps (créatures, billes) | Collision cercle-rectangle : le corps est repoussé hors du rectangle, la vitesse normale est renvoyée avec `restitution_murs`, comme pour les murs extérieurs. La résolution est répétée (8 passes au plus) tant que le corps touche un obstacle : sinon, coincé entre les deux coins d'un passage, il finirait par passer. |
| Granules (repousse et départ) | Jamais dans un obstacle. Une position tirée dans un obstacle est refusée, comme une position qui chevauche une autre granule (mêmes « 1 + 10 tirages »). Le gradient s'applique toujours. |
| Créatures au départ, réensemencement | Jamais dans un obstacle (même règle de refus). |
| Nouveau-né | Placé comme aujourd'hui ; s'il touche un obstacle, la collision le repousse au pas suivant. |
| Morsure | Aucune règle nouvelle. Les murs ont une épaisseur de 2, bien plus que la portée de la mâchoire (0,3) : on ne mord pas à travers un mur. Un prédateur posté à l'entrée d'un passage peut mordre une proie qui sort, ce qui est voulu. |
| Vue | **Inchangée** : les murs ne cachent rien, et les créatures ne voient pas les murs (pas de nouveau canal, voir §9). |

L'épaisseur de 2 sert aussi à empêcher un corps rapide de traverser un mur en un pas (un pas dure 1/30 s). Un test le vérifie à la vitesse la plus grande observée.

### 3.3 Configuration

On ajoute une liste `[[fourres]]` dans le TOML, vide par défaut :

```toml
[[fourres]]
centre = [25.0, 25.0]
cote = 14.0
epaisseur = 2.0
passage = 2.3
```

La validation refuse :
- un fourré qui sort du monde ;
- deux fourrés qui se chevauchent ;
- un passage plus large que le côté intérieur ;
- toute valeur non positive.

Si la liste est vide, aucun code nouveau ne s'exécute, et les **empreintes de référence restent inchangées**.

## 4. Mesures

`stats.csv` gagne trois colonnes, après celles des bandes :
- `herbivores_dans_fourres` ;
- `carnivores_dans_fourres` ;
- `granules_dans_fourres`.

« Dans un fourré » veut dire que le centre est à l'intérieur de l'enclos. Une courbe `population-dans-fourres.svg` est ajoutée.

## 5. Démo (protocole amorcé, critère inchangé)

`config/climat-refuges.toml` reprend `config/climat.toml` (100 × 100, gradient 0,8), avec **4 fourrés** de côté 14 :
- centres en (25, 25), (75, 25), (25, 75) et (75, 75) ;
- deux au sud (riches) et deux au nord (pauvres) ;
- environ 8 % de la surface avec les murs, 4 % à l'intérieur (côté intérieur 10).

Le protocole est le même que celui du §3.1 du rapport : 95 proies-5a et 5 prédateurs-amorces, 8 répliques de 20 h, plancher jusqu'à 8 h. Le critère de coexistence est inchangé : au moins 6 répliques sur 8. On compare à la survie des carnivores du §3.1 (médiane 40 min). Durée de calcul : environ 55 min.

Ce qu'on veut voir (rapporté, sans seuil) :
- des herbivores restent dans les fourrés quand le dehors se vide ;
- les carnivores passent les creux ;
- le rayon des herbivores reste près de 1,0 ou se sépare entre petits « habitants des fourrés » et gros « coureurs ».

## 6. Rejeu et visionneuse

Le format de rejeu **ne change pas** : l'en-tête contient déjà la configuration complète en TOML, fourrés compris.

Le pont C gagne une fonction, `gf_obstacles_depuis_config`, qui renvoie les rectangles des obstacles à partir de la configuration TOML de l'en-tête (la visionneuse lit les rejeux elle-même, en C#), avec la propriété mémoire documentée et les pointeurs nuls vérifiés. La visionneuse dessine ces rectangles en gris. Unity ne calcule rien : les rectangles viennent du cœur.

Sans ce dessin, les captures montreraient des créatures arrêtées par des murs invisibles.

## 7. Tests

- Découpage d'un fourré en 8 rectangles ; passages à la bonne largeur.
- Une créature de rayon 1,1 traverse un passage ; une créature de rayon 1,25 est bloquée.
- Un corps lancé vite contre un mur ne le traverse pas.
- Aucune granule ni créature placée dans un obstacle, même avec le gradient.
- Monde avec fourrés : déterministe, et l'invariant du cycle fermé de l'énergie reste exact.
- Liste vide : empreintes de référence inchangées.
- Validation : chaque refus du §3.3.
- `stats.csv` : les comptes dans les fourrés sont cohérents (jamais plus que le total).
- Pont C : fonction des obstacles, y compris avec un pointeur nul.

## 8. Plan des commits

Un commit à la fois, avec ton « oui » avant chacun.

1. **Cœur : fourrés et obstacles** (environ 45 min) : configuration, validation, collisions, placements, tests, `SPEC.md`, `GLOSSAIRE.md` (Fourré, Obstacle), `DECISIONS.md`.
2. **Atelier et visionneuse** (environ 45 min) : colonnes et courbe du §4, `config/climat-refuges.toml`, fonction du pont C, dessin dans Unity (tests en mode batch, Unity fermé), `README.md`.
3. **Démo** (environ 1 h 15, dont 55 min de calcul) : rapport dans `PREUVES-ETAPE-5c.md` (§3.4), courbes, puis tes captures.

## 9. Hors périmètre

- Vue bloquée par les murs, canal « obstacle » pour les yeux. Ces deux changements toucheraient le nombre d'entrées du cerveau et rendraient incompatibles les génomes proies-5a et prédateur-amorce.
- Obstacles d'autre forme que les fourrés, murs placés au hasard, labyrinthes.
- Coût du froid (choix Y) et plancher permanent de prédateurs (choix Q).
- Fourrés dans le monde de 200 × 200 : un passage ultérieur si le 100 × 100 réussit.

## 10. Choix soumis au porteur du projet

1. **Passage de 2,3** : un refuge absolu contre tout prédateur capable de mordre (§2). La variante, un passage plus large (par exemple 3,0), ferait un refuge seulement partiel, où les petits prédateurs entreraient.
2. **4 fourrés de 14 × 14 aux quatre « coins intérieurs »** (§5), soit environ 4 % de surface protégée (intérieurs de 10 × 10).
3. **Garder le gradient 0,8**, pour comparer au §3.1. On pourrait aussi l'enlever et comparer au neuvième passage de la 5b, mais cela ferait changer deux choses à la fois par rapport au dernier essai.
4. **Pas de vue bloquée** (§9).
