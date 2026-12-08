# Genofauna — Preuves de réalisation de l'étape 5a (Évolution)

Ce rapport de vérification est destiné à une relecture indépendante. Il se réfère à `docs/Etape-5a.md` (§11 « Définition de terminé »).

- **Date des vérifications** : 8 décembre 2026, sur le PC de développement (Windows 11, 22 fils).
- **Fraîcheur des sorties** : les sorties citées viennent d'exécutions faites au moment de la rédaction. L'affichage dans Unity a été vérifié par le porteur du projet ; les preuves sont des captures d'écran (§2.7).
- **Dépôt** : https://github.com/emmanuelchauvin/Genofauna (privé), branche `main`. Les commits de l'étape sont listés au §3.1.

## 1. Synthèse

| # | Critère de « terminé » (Etape-5a.md §11) | Statut | Preuve |
| --- | --- | --- | --- |
| 1 | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI ; tests Unity verts | ✅ | §2.1 |
| 2 | L'invariant du cycle fermé tient exactement avec naissances et réensemencements | ✅ | §2.2 |
| 3 | `evoluer` est déterministe, quel que soit le nombre de répliques en parallèle | ✅ | §2.3 |
| 4 | Démo du §9 faite, résultat rapporté | ✅ **critère atteint, 8 répliques sur 8** | §2.4 |
| 5 | La visionneuse affiche des créatures évoluées (corps variables, neurones cachés, couleur par lignée) | ✅ | §2.7 |
| 6 | Performances notées dans `DECISIONS.md` | ✅ | §2.8 |
| 7 | Documents mis à jour | ✅ | §3.2 |
| 8 | Rapport avec courbes, tableau de `comparer` et captures | ✅ | ce document |

Deux points méritent l'attention du relecteur :

- le **test de sanité** ne juge plus « les granules mangées par minute de vie » mais **la durée de vie des clones** dans un monde fixe, par décision du porteur du projet (§2.5, `DECISIONS.md` du 2026-12-08) ;
- `energie_totale_max` vaut **60 000** dans `config/evolution.toml`, au lieu des 20 000 proposés : à 20 000, le monde s'éteint en moins de 10 minutes (décision du 2026-12-07).

## 2. Preuves

### 2.1 Qualité du code

```
cargo fmt --all --check                                   → aucun écart
cargo clippy --workspace --all-targets -- -D warnings     → aucun avertissement
cargo test --workspace
  genofauna-core : 125 réussis, 0 échec, 1 ignoré
  genofauna-ffi  :   4 réussis
  genofauna-lab  :  35 réussis, 0 échec, 5 ignorés (tests longs)
```

Tests Unity en mode édition (Unity fermé, ligne de commande) : **15 sur 15** (8 du lecteur de rejeu, 7 nouveaux sur le schéma du cerveau et la lignée, `TestsReseau.cs`).

La CI GitHub Actions est verte sur chaque commit de l'étape.

Les empreintes des étapes précédentes sont inchangées : `determinisme --config config/comparaison.toml --pas 100000` donne toujours `2043db9c87ec6b3b`.

### 2.2 Cycle fermé de l'énergie

Le test `genofauna-core` « l'invariant du cycle fermé tient à chaque pas sur 100 000 pas d'évolution » vérifie, à chaque pas, que granules + créatures (réserve et corps) + réservoir = `energie_totale_max`, en millièmes exacts, naissances, morts et réensemencements compris. Le bilan d'une naissance est aussi testé seul : le parent perd exactement `energie_initiale + energie_corps du petit + cout_reproduction`, le réservoir gagne exactement `cout_reproduction`.

### 2.3 Déterminisme

- Test : `evoluer` donne des fichiers identiques (stats, archive, population) avec 1 ou 3 répliques.
- Démo : la réplique 1 de 10 h, lancée seule, donne un `stats.csv` et un `population-final.json` identiques octet pour octet à ceux de la même réplique lancée dans le lot de 8 (`cmp` sans différence).
- `rejeu-verifier target/evo1/replique-4/fenetre-fin.gfrj` : 12 empreintes comparées, « Rejeu conforme : oui ».

### 2.4 Démo et critère de réussite

```
genofauna-lab evoluer --config config/evolution.toml --duree 36000 --repliques 8 --sortie target/evo1
genofauna-lab meilleur --dossier target/evo1/replique-<n> --sortie target/evo1/replique-<n>/meilleur.json   (n = 1 à 8)
genofauna-lab comparer --config config/comparaison.toml --pas 30000 --graines 10 --genome target/evo1/replique-*/meilleur.json
```

Résumé d'`evoluer` (78 s de temps réel pour les 8 répliques) :

```
réplique    fin  population génération max naissances réensemencements câbles actifs neurones cachés
       1 complète       50            121       4749              132          3.12            0.12
       2 complète       53            116       4502              143          3.55            0.43
       3 complète       35             98       4856              122          7.14            1.23
       4 complète       40            121       4643              114         10.10            2.50
       5 complète       39            118       4848              105          7.36            0.97
       6 complète       62             92       4628              132          4.34            1.00
       7 complète       53            127       4728              122          7.87            0.15
       8 complète       54            115       4516              132          4.15            0.17
```

Tableau de `comparer` (20 créatures, graines 1 à 10, 1 000 s simulées au plus) :

```
cerveau        durée de vie moy. (s)  granules mangées / créature  survivantes à la fin  ÷ braitenberg
braitenberg                    161.2                        11.31               1 / 200          100 %
hasard                          49.7                         0.47               0 / 200           31 %
immobile                        83.7                         0.02               0 / 200           52 %
génome 1                       908.7                        83.74             166 / 200          564 %
génome 2                       876.7                        75.86             156 / 200          544 %
génome 3                       906.3                       127.48             168 / 200          562 %
génome 4                       923.9                       118.05             174 / 200          573 %
génome 5                       856.4                       118.05             155 / 200          531 %
génome 6                       874.8                        81.41             155 / 200          543 %
génome 7                       873.8                        90.30             159 / 200          542 %
génome 8                       901.1                       114.98             166 / 200          559 %
```

**Critère** (au moins 6 répliques sur 8 à 90 % de Braitenberg, et nettement au-dessus de `hasard`) : **atteint sur 8 répliques sur 8**, de 531 % à 573 %, contre 31 % pour `hasard`.

Limite de la mesure : la plupart des clones évolués vivent encore à la fin des 1 000 s (155 à 174 sur 200). Leur durée de vie moyenne est donc plafonnée, et la vraie est plus longue.

**Part du corps et du cerveau** (mesure complémentaire, `target/evo1/separation/`, mêmes réglages que `comparer`) :

| Génome | Durée de vie (s) | ÷ braitenberg |
| --- | --- | --- |
| Braitenberg, corps de l'étape 3 (contrôle : égal à la ligne `braitenberg`) | 161,2 | 100 % |
| Braitenberg, corps de rayon 1,0 | 269,6 | 167 % |
| Cerveau évolué de la réplique 2, corps de l'étape 3 | 246,8 | 153 % |
| Cerveau évolué de la réplique 8, corps de l'étape 3 | 373,0 | 231 % |
| Génome complet de la réplique 2 | 876,7 | 544 % |
| Génome complet de la réplique 8 | 901,1 | 559 % |

Le cerveau évolué bat Braitenberg à lui seul ; corps et cerveau évolués ensemble font bien mieux que chacun séparément (le cerveau est réglé pour ses propres yeux, plus portants).

**Le plancher** n'a servi qu'au démarrage : 105 à 143 réensemencements par réplique, tous dans les 24 premières minutes simulées, aucun ensuite. Après la première heure, la population n'est jamais descendue sous 30.

### 2.5 Test de sanité

`cargo test -p genofauna-lab --release -- --ignored sanite_de_l_evolution` : 3 répliques de 2 h simulées. Conditions : la population ne s'éteint pas ; le nombre moyen de câbles actifs est supérieur à 0 ; la durée de vie moyenne des clones (monde de comparaison) des génomes vivants à la fin de la 2e heure dépasse celle de la 1re heure.

```
réplique 1, clones : 4.553 puis 4.260 granules par minute de vie, 493 puis 621 s de vie moyenne
réplique 2, clones : 5.824 puis 5.296 granules par minute de vie, 390 puis 738 s de vie moyenne
réplique 3, clones : 5.326 puis 4.502 granules par minute de vie, 276 puis 567 s de vie moyenne
câbles actifs à la fin : 4.38 ; clones : 387 puis 642 s de vie, 5.234 puis 4.686 granules par minute de vie
test evolution::tests::sanite_de_l_evolution ... ok
```

Réussi : aucune extinction, 4,38 câbles actifs en moyenne, durée de vie des clones de 387 s (1re heure) à 642 s (2e heure).

Écart à la spécification : `Etape-5a.md` §8 demandait que « les granules mangées par minute de vie augmentent ». Mesurée dans le monde d'évolution, cette grandeur dépend surtout de la densité de nourriture, qui change avec la population ; elle ne montrait pas le progrès des génomes, ni dans le monde d'évolution ni en clones. Le porteur du projet a décidé de juger la durée de vie des clones (`DECISIONS.md`, 2026-12-08). Les courbes du §2.6 confirment ce constat : sur 10 h, les granules par minute de vie montent dans 5 répliques et baissent dans 3.

### 2.6 Courbes d'évolution

Tracées par `python scripts/courbes-evolution.py target/evo1 docs/preuves-etape-5a` (moyenne de chaque heure simulée, une ligne par réplique).

![Câbles actifs](preuves-etape-5a/cables.svg)

![Neurones cachés](preuves-etape-5a/neurones.svg)

![Granules mangées par minute de vie](preuves-etape-5a/granules-par-minute.svg)

![Population](preuves-etape-5a/population.svg)

![Rayon moyen](preuves-etape-5a/rayon.svg)

Lecture :

- les **câbles actifs** passent de 0 (génome de départ) à 1,2 à 2,3 en moyenne dès la 1re heure, puis 3 à 9,5 à la 10e heure ;
- les **neurones cachés** restent rares dans 4 répliques (moins de 0,4 en moyenne) et s'installent dans les 4 autres (0,8 à 2,3) ;
- le **rayon** descend au minimum permis (1,0) en 2 à 3 heures dans toutes les répliques : un petit corps coûte moins cher à entretenir et à fabriquer ;
- la **population** se stabilise entre 35 et 65 créatures.

### 2.7 À quoi ressemblent les créatures évoluées

**Corps.** Les 8 meilleurs génomes ont le plus petit corps permis (rayon 1,0) ; leurs yeux voient plus loin que ceux de l'étape 3 (portée 16 à 25 au lieu de 15) ; leurs déplaceurs sont un peu plus forts (force 1,0 à 1,5). Une seule réplique (7) a gardé 3 paires d'yeux.

**Câblage.** Les 8 ont retrouvé le **câblage croisé de Braitenberg** : l'œil gauche excite le déplaceur droit (poids +1,0 à +3,9), ce qui fait tourner vers la nourriture. Presque tous y ajoutent une **inhibition du même côté** (œil gauche → déplaceur gauche, poids −0,5 à −1,9), directement ou par un neurone caché, ce qui rend le virage plus franc. Leurs biais de sortie (0,3 à 0,9) les font avancer en continu. L'évolution n'a donc pas inventé une autre stratégie : elle a retrouvé celle de Braitenberg et l'a renforcée.

Exemple, réplique 8 (sans neurone caché) :

```
œil gauche → déplaceur droit  +0,98      œil droit → déplaceur gauche  +1,43
œil gauche → déplaceur gauche −1,93      œil droit → déplaceur droit   −1,03
biais : gauche 0,78, droite 0,70
```

**Dans la visionneuse.**

Créature n° 184555 de la réplique 7 (`target/evo1/replique-7/fenetre-fin.gfrj`, vers 9 h 56 simulées), sélectionnée par le porteur du projet :

![Créature évoluée : 3 paires d'yeux, un neurone caché](preuves-etape-5a/creature-evoluee-six-yeux.png)

On y voit :

- un **corps évolué** : rayon 1,0 (masse 0,4), **3 paires d'yeux** numérotées « œil G 1 » à « œil D 3 », avec leurs cônes de vision de portées différentes ;
- la **lignée** : génération 123, son parent, son fondateur (n° 45) et le petit carré à la couleur de sa lignée ;
- le **schéma du cerveau** : 11 câbles actifs, un **neurone caché** (cercle bleu) dans la colonne du milieu, et les 3 câbles inactifs **en pointillé**. Les gros câbles verts sont croisés (œil gauche → déplaceur droit, œil droit → déplaceur gauche), comme chez Braitenberg.

Défaut corrigé après cette capture : le titre du cerveau (« 11 câbles actifs, 3 inactifs, 1 caché ») était coupé par la largeur du panneau ; les câbles inactifs et les neurones cachés sont maintenant sur une seconde ligne.

Couleur par lignée (bouton « Lignée »), au début de la réplique 4 (`target/evo1/replique-4/fenetre-0.gfrj`, 29 s simulées) : les 100 créatures de départ sont chacune leur propre fondateur, donc chacune a sa teinte. La créature sélectionnée (n° 29, génération 0, née au départ) a le génome de départ : aucun câble, rayon 1,5.

![Couleur par lignée au début d'une réplique](preuves-etape-5a/couleur-par-lignee.png)

À la fin des 10 h, une ou deux lignées ont remplacé toutes les autres : dans `fenetre-fin.gfrj`, presque toutes les créatures ont la même teinte (fondateur n° 45 dans la réplique 7, n° 7288 dans la réplique 1 à 2 h).

### 2.8 Performances et taille

| Mesure | Valeur |
| --- | --- |
| 1 réplique de 10 h simulées (1 080 001 pas), seule | 52 s, environ 20 800 pas/s |
| 8 répliques de 10 h en parallèle | 78 s en tout |
| `meilleur` sur une réplique (environ 90 à 100 génomes, 3 graines) | 6 à 13 s |
| `comparer` (11 lignes, 10 graines, 30 000 pas) | 3,1 s |
| Fichiers d'une réplique de 10 h | 33 à 45 Mo |
| Fenêtre de rejeu de 2 min / de fin (5 min) | 2 à 4 Mo / 5 à 10 Mo |

## 3. Livrables

### 3.1 Commits de l'étape

| Commit | Contenu |
| --- | --- |
| `b8ff50c` | Préalable : `config/evolution.toml` et rejeu aux corps variés |
| `d52943e` | Préalable : `.meta` du rejeu aux corps variés |
| `1c8002f` | Génome et cerveau généralisé |
| `783a93b` | Mutations, reproduction, plancher et archive |
| `4b4f140` | Rejeu version 2 et fenêtres de rejeu |
| `2529a1d` | `evoluer`, `meilleur` et `comparer --genome` |
| `3153460` | Décisions du porteur du projet (énergie, plancher, test de sanité) |
| `e46bc1e` | Population de chaque heure et test de sanité en clones |
| `3c9492e` | Le test de sanité juge la durée de vie des clones |
| `a0957ce` | Visionneuse de l'évolution (lignée, neurones cachés, couleur par lignée) |
| (ce commit) | Démo, courbes, documents et ce rapport |

### 3.2 Documents

- `docs/SPEC.md` : section « Étape 5a — Évolution » (génome, prix du corps et du cerveau, mutations, reproduction, plancher, archive, atelier, rejeu).
- `docs/GLOSSAIRE.md` : Génome et Mutation précisés ; Génération, Parent, Fondateur, Lignée, Archive, Réensemencement, Réplique, Fenêtre de rejeu, Neurone caché ajoutés.
- `docs/FORMAT-REJEU.md` : version 2 (commit `4b4f140`).
- `docs/DECISIONS.md` : énergie du monde, plancher, test de sanité, visionneuse, performances, résultat de la démo, part du corps et du cerveau, script des courbes.
- `README.md` : `evoluer`, `meilleur`, `comparer --genome`, visionneuse (lignée), courbes, démo.

## 4. Reproduire les vérifications

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p genofauna-lab --release -- --ignored sanite_de_l_evolution --nocapture
cargo build -p genofauna-lab --release
target/release/genofauna-lab evoluer --config config/evolution.toml --duree 36000 --repliques 8 --sortie target/evo1
target/release/genofauna-lab meilleur --dossier target/evo1/replique-1 --sortie target/evo1/replique-1/meilleur.json   # 1 à 8
target/release/genofauna-lab comparer --config config/comparaison.toml --pas 30000 --graines 10 --genome target/evo1/replique-*/meilleur.json
target/release/genofauna-lab rejeu-verifier target/evo1/replique-4/fenetre-fin.gfrj
python scripts/courbes-evolution.py target/evo1 docs/preuves-etape-5a
# Unity fermé : tests en mode édition (README, « Tests de la visionneuse »)
# Unity : scène Visionneuse, Play, ouvrir target/evo1/replique-4/fenetre-fin.gfrj
```

## 5. Écarts et limites connus

- **Critère du test de sanité changé** (§2.5), par décision du porteur du projet.
- **Énergie du monde** : 60 000 au lieu de 20 000 (`DECISIONS.md`, 2026-12-07).
- **Durée de vie plafonnée** dans `comparer` : les génomes évolués survivent souvent jusqu'à la fin des 1 000 s ; l'écart réel avec Braitenberg est donc sous-estimé.
- **Le petit corps aide** : une partie de l'avantage vient du rayon minimal (§2.4) ; le cerveau seul reste au-dessus de Braitenberg.
- **Valeurs des neurones cachés dans la visionneuse** : recalculées à partir des entrées enregistrées, pour l'affichage seulement (`DECISIONS.md`).
- **Comparaisons sans prix du cerveau** : `comparer` et `meilleur` jugent les génomes avec l'évolution inactive, donc sans `cout_neurone` ni `cout_cable`, comme Braitenberg.
