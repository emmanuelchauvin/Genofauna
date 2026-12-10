# Genofauna — Étape 5c, cinquième passage : reconnaître les siens (choix 2)

Document de cadrage, **à valider par le porteur du projet avant tout code**. Il fait suite à `docs/PREUVES-ETAPE-5c.md` §3.9 (croissance des petits) et §3.10 (qui tue les jeunes carnivores). Il ajoute une règle du monde. Aucun génome ne change de version.

## 1. Objectif

Avec la croissance des petits (§3.9), les carnivores ont tenu plus longtemps que jamais dans le monde de 100 × 100 : survie médiane d'environ 50 min après le plancher, contre 8 min sans croissance. Mais deux tiers des carnivores meurent tués, presque tous avant d'être adultes.

La mesure du §3.10 a nommé les tueurs. Les jeunes carnivores sont tués :
- à 83-85 % par des **carnivores**, adultes neuf fois sur dix ;
- le reste par des omnivores, et par des herbivores à mâchoire.

Rien, dans les règles, ne permet à une créature de distinguer un petit de sa famille d'une proie.

La règle proposée : **une créature ne mord jamais une créature de sa propre lignée.** C'est la forme la plus simple de la reconnaissance de parenté qu'on observe dans la nature. On mesure ensuite si les jeunes carnivores atteignent l'âge adulte, et si les carnivores passent les creux.

## 2. Ce qu'est « sa lignée »

Chaque créature connaît déjà son **fondateur** (`Creature::fondateur`) : l'ancêtre né au démarrage ou par réensemencement, dont elle descend par une suite de naissances. Deux créatures sont **de la même lignée** si elles ont le même fondateur.

- C'est une donnée déjà calculée et déjà déterministe : aucun tirage, aucun calcul de parenté.
- Une proie ne peut pas tricher : on ne naît pas dans la lignée d'un prédateur en lui ressemblant.
- Les créatures de départ et chaque créature réensemencée (le plancher) sont **chacune leur propre fondateur**. Pendant le plancher, il y a donc beaucoup de lignées de carnivores qui peuvent encore se manger entre elles. Après le plancher, seules restent celles qui ont survécu, souvent une ou deux.

### Variantes écartées (§9, choix 1)

- **Parenté proche** (parent et enfants, frères et sœurs) : plus fidèle à la nature, mais il faudrait garder l'arbre de famille des morts, et l'effet serait beaucoup plus faible.
- **Ressemblance des génomes** (rayon, régime, yeux proches) : plus naturel, sans rien d'invisible, mais une proie pourrait évoluer pour ressembler à un prédateur et ne plus être mangée. Il faudrait aussi choisir une distance et un seuil, donc deux paramètres de plus.

## 3. La règle

### 3.1 Pas de morsure dans la lignée

Une créature **ne mord pas** une créature qui a le même fondateur qu'elle.

- La règle vaut pour **toutes les créatures**, quelle que soit leur classe : la classe ne sert qu'aux statistiques (Etape-5b §5.4), une règle ne peut pas en dépendre.
- Les autres conditions de la morsure ne changent pas (mâchoire, portée, rapport des tailles).
- Un herbivore à mâchoire d'une autre lignée peut toujours mordre un jeune carnivore. La règle ne protège que de sa famille.

### 3.2 La vue suit la règle (§9, choix 2)

Les canaux de la vue sont définis comme « une créature qu'on pourrait mordre » et « une créature qui pourrait me mordre » (SPEC, Perception). Pour qu'ils gardent ce sens :
- **petite créature** : une créature de la même lignée n'y apparaît plus ;
- **danger** : une créature de la même lignée n'y apparaît plus.

Une seule fonction « peut mordre » sert alors à la morsure, aux deux canaux et au relevé des bilans (« proies à portée »). Le nombre de canaux ne change pas, et les génomes restent compatibles.

Sans cela, un carnivore continuerait à voir ses petits comme des proies, et à leur courir après sans pouvoir les mordre. Ses petits, eux, continueraient à le fuir.

### 3.3 Énergie

Une morsure refusée n'a simplement pas lieu : aucune énergie ne bouge. Le cycle fermé reste exact sans calcul nouveau.

### 3.4 Configuration

Un nouveau champ de `[predation]`, **faux par défaut** :

```toml
[predation]
epargner_sa_lignee = true   # absent ou false : la règle d'avant
```

Sans ce champ, aucun code nouveau ne s'exécute, et les **empreintes de référence restent inchangées**.

## 4. Mesures

Une seule mesure nouvelle, hors de l'empreinte comme les précédentes : **le tueur est-il de la même lignée que sa victime ?**
- Nouvelle colonne `tueur_meme_lignee` (0 ou 1) dans `bilans-carnivores.csv`, et une ligne de plus dans la section « Tueurs » de `scripts/bilan-predateurs.py`.
- Sans la règle, elle dit combien du cannibalisme du §3.10 se passe dans la famille, et donc ce que la règle peut gagner au mieux. On la calcule en rejouant le §3.9 (mêmes graines, `stats.csv` identiques).
- Avec la règle, elle doit valoir 0 partout. C'est une vérification de plus.

Les colonnes existantes suffisent pour le reste : la part des carnivores tués (67 % au §3.9), l'âge à la mort et la part des jeunes.

## 5. Démo (protocole amorcé, critère inchangé)

`config/climat-lignee.toml` = `config/climat-croissance.toml` (§3.9 : nourriture × 2, croissance 0,5 ; 30 s) plus `epargner_sa_lignee = true`, **rien d'autre**.

- Protocole du §3.1 : 95 proies-5a, 5 prédateurs-amorces, 8 répliques de 20 h, plancher jusqu'à 8 h.
- Critère de coexistence inchangé : au moins 6 répliques sur 8 avec des carnivores à la fin, sans réensemencement après la 8e heure.
- Comparaison : la survie des carnivores du §3.9 (médiane ~50 min, jusqu'à 4 h 28).
- Calcul : environ 50 min pour la démo, et autant pour rejouer le §3.9 avec la nouvelle mesure.

Ce qu'on veut voir (rapporté, sans seuil) :
- les jeunes carnivores atteignent l'âge adulte ;
- les carnivores sont plus nombreux après le plancher, et passent les creux ;
- les gains des carnivores montent quand ils se raréfient (la force de rappel du §3.9).

## 6. Rejeu et visionneuse

Le format de rejeu **ne change pas** : le fondateur de chaque créature est déjà dans les événements de naissance, et la configuration complète est dans l'en-tête.

La bibliothèque native de Unity est à recompiler pour qu'elle lise le nouveau champ de la configuration.

## 7. Tests

- Un carnivore adulte ne mord pas un petit de sa lignée à sa portée ; il mord un petit d'une autre lignée, toutes choses égales par ailleurs.
- Règle absente : il mord les deux, comme avant.
- Vue : un petit de la même lignée n'apparaît pas dans le canal « petite créature », et un adulte de la même lignée n'apparaît pas dans le canal « danger » du petit.
- Le relevé ne compte pas les créatures de la même lignée parmi les proies à portée.
- La colonne `tueur_meme_lignee` vaut 1 pour une morsure dans la lignée, et 0 sinon (monde sans la règle).
- Monde avec la règle : déterministe, et l'invariant du cycle fermé de l'énergie reste exact.
- Champ absent : empreintes de référence inchangées.

## 8. Risques

1. **Le cannibalisme entre lignées reste possible.** Si plusieurs lignées de carnivores survivent au plancher, elles continuent à se manger les petits. La mesure du §4 dira quelle part du cannibalisme est dans la famille.
2. **Les omnivores et herbivores à mâchoire** (15 à 17 % des tueurs au §3.10) ne sont pas concernés, sauf s'ils descendent du même fondateur que leur victime.
3. **Le cannibalisme régulait peut-être les carnivores.** Sans lui, une lignée pourrait grossir, vider les proies, puis s'effondrer d'un coup (le cycle d'expansion et d'effondrement de la 5b). La démo le dira.
4. **Une lignée ne se mange plus jamais**, même quand ses membres sont devenus très différents. Par exemple, une branche d'une lignée de carnivores redevenue herbivore ne serait plus chassée par ses cousins carnivores. Ce cas devrait rester rare.
5. **Une connaissance invisible** : la créature « sait » qui est de sa famille sans l'avoir vu. C'est un raccourci assumé, comme l'odeur ou la reconnaissance chimique chez beaucoup d'animaux.

## 9. Choix soumis au porteur du projet

1. **La lignée, c'est le même fondateur** (§2). Variantes : la parenté proche, ou la ressemblance des génomes.
2. **La vue suit la règle** (§3.2). Variante : vue inchangée, moins de code, mais des carnivores qui chassent leurs petits sans pouvoir les mordre.
3. **La mesure du §4 dans le même commit que la règle**, et le §3.9 rejoué avec elle avant la démo. Variante : mesurer d'abord seul (un commit et 50 min), puis décider si la règle vaut la peine.
4. **Monde de démo** : `climat-croissance.toml` + la règle (§5), pour comparer au §3.9.

## 10. Plan des commits

Un commit à la fois, avec ton « oui » avant chacun.

1. **Cœur : la règle et la mesure** (environ 1 h) : configuration, fonction « peut mordre » pour la morsure, la vue et le relevé, `Tueur.meme_lignee` et sa colonne, script des bilans, tests, `SPEC.md`, `GLOSSAIRE.md` (Lignée), `DECISIONS.md`.
2. **Démo** (environ 2 h, dont 1 h 40 de calcul) : le §3.9 rejoué avec la mesure, `config/climat-lignee.toml`, bibliothèque native recompilée, rapport dans `PREUVES-ETAPE-5c.md` (§3.11), courbes et bilans.

## 11. Hors périmètre

- Un nouveau canal de vue (« congénère »), qui changerait le nombre d'entrées du cerveau.
- Une interdiction selon le régime (choix 1, écarté par le porteur du projet).
- Toute règle sur la taille, la croissance ou la nourriture : une seule variable change.
