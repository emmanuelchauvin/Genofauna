# Genofauna — Preuves de l'étape 5b (La mâchoire), dixième passage

**Étape close le 9 décembre 2026** (décision au §4) : la suite est l'étape 5c « Climat et refuges ».

Ce rapport se réfère à `docs/Etape-5b.md` (§8 « Démo et critères », §10 « Définition de terminé »). Le code est complet et vérifié. Au dernier passage (§3.12), le critère de fuite est atteint, mais pas celui de coexistence. Après un premier passage (§3.4), le porteur du projet a retenu deux changements (choix A et B, `DECISIONS.md` du 2026-12-08) :

- **A.** `rapport_taille_max` = 0,8 : une créature de même taille n'est plus mordue ni vue comme proie ;
- **B.** plancher des carnivores : au moins 5 carnivores vivants pendant la première heure du protocole amorcé.

Le §3 rend compte de ce deuxième passage. Le porteur du projet a ensuite retenu les choix C et D (rendement de prédation 0,9 ; prédateur amorcé au régime 0,7) : le troisième passage est au §3.5. Puis il a retenu G, E et H (morsure de 300, `fuite` en 100 × 100, monde d'évolution dense en 100 × 100) : le quatrième passage est au §3.6. Enfin il a retenu I et J (5 prédateurs parmi 95 proies au départ ; `cout_machoire` 0,3 → 0,1) : le cinquième passage est au §3.7. Puis il a retenu L et K (prédateur amorcé au rayon 1,3 ; plancher des prédateurs prolongé à 4 h, ce qui change le critère de coexistence) : le sixième passage est au §3.8. Enfin il a retenu N (prédateur amorcé de nouveau au rayon 1,5, plancher de 4 h gardé) : le septième passage est au §3.9. Puis il a retenu S et O (débit de nourriture doublé dans le monde de prédation ; nouvelle règle des charognes) : le huitième passage est au §3.10. Puis il a retenu T et U (débit de nourriture doublé encore ; plancher des prédateurs de 8 h, ce qui change de nouveau le critère) : le neuvième passage est au §3.11. Enfin il a retenu W (monde 4 fois plus grand, `config/predation-grand.toml`) : le dixième passage, le plus récent, est au §3.12. Aucune autre règle n'a été changée ; les hypothèses et les choix restants sont au §4, la décision revient au porteur du projet.

- **Date** : 8 décembre 2026, sur le PC de développement (Windows 11, 22 fils).
- **Dépôt** : branche `main`, commits du §5.

## 1. Synthèse

| # | Critère (Etape-5b.md §10) | Statut | Preuve |
| --- | --- | --- | --- |
| 1 | Préalables dans un commit séparé : mesure non saturée, plancher par classe | ✅ | `f6d1097` |
| 2 | `fmt`, `clippy`, tests en local et en CI ; tests Unity verts | ✅ | §2.1 |
| 3 | Empreintes des étapes précédentes inchangées sans prédation | ✅ | §2.2 |
| 4 | Invariant du cycle fermé exact avec la prédation | ✅ | §2.2 |
| 5 | Protocole amorcé : résultat rapporté | ✅ rapporté : fuite **atteint** (8/8), coexistence **NON atteinte** (0/8) | §3.12 |
| 6 | Protocole spontané : résultat rapporté, réplique par réplique | ✅ rapporté, **la prédation n'émerge pas** | §3.2 |
| 7 | Visionneuse : mâchoires, couleur par régime, morsures, classes | ✅ vérifiée à l'écran par le porteur du projet | §2.3 |
| 8 | Documents mis à jour | ✅ | §5 |
| 9 | Rapport avec courbes par classe, répartition du régime, matrices de `tournoi`, captures | ✅ courbes et matrices au §3 ; captures d'un prédateur et d'une proie en fuite au §2.3 | §2.3, §3 |

## 2. Vérifications

### 2.1 Qualité du code

```
cargo fmt --all --check                                   → aucun écart
cargo clippy --workspace --all-targets -- -D warnings     → aucun avertissement
cargo test --workspace
  genofauna-core : 151 réussis, 0 échec, 1 ignoré
  genofauna-ffi  :   4 réussis
  genofauna-lab  :  45 réussis, 0 échec, 6 ignorés (tests longs)
```

Tests Unity en mode édition (Unity fermé) : **18 sur 18**, avec le rejeu de test régénéré après les choix A et B. CI verte sur chaque commit poussé.

### 2.2 Compatibilité et cycle fermé

`cargo test -p genofauna-lab --release -- --ignored empreintes_de_reference invariant_de_l_energie_tient_avec` : 3 réussis.

- Empreintes de référence inchangées : `2043db9c87ec6b3b`, `b06978942a04dfcf`, `b91321a70187c2d4` (étape 3), `84359cb714fda8e8` (évolution de l'étape 5a, 20 000 pas).
- Invariant exact à chaque pas sur 100 000 pas de `config/predation.toml` avec la population amorcée : morsures, morts tuées, carcasses et naissances comprises.
- `evoluer` avec la prédation et une population de départ donne les mêmes fichiers avec 1 ou 8 répliques (test `evoluer_avec_une_population_de_depart_…`).

### 2.3 Visionneuse

Vérifiée à l'écran par le porteur du projet sur `petit.gfrj` (prédation active) : couleur par régime, crocs cernés, éclairs de morsure, classe et proies tuées dans le panneau, entrées par œil et par canal, schéma du cerveau à 18 entrées (entrées sans câble masquées).

Captures du critère 9 (9 décembre 2026), dans `target/pred-amorce/replique-8/fenetre-7.gfrj` (neuvième passage, monde de 100 × 100, début de la 7e heure, 94 herbivores et 20 carnivores), au même instant (7:00:08) et au même endroit, en haut à gauche :

**Un prédateur en chasse.** N° 537048, génération 25, carnivore évolué (régime 0,80, mâchoire 0,62, rayon 1,5), une proie déjà tuée. Son œil gauche voit une petite créature (0,57, contre 0,34 à droite) : déplaceur droit à 1,00, gauche à 0, il tourne vers elle. Son cerveau a 22 câbles actifs et 4 neurones cachés (le prédateur amorcé en avait 4, sans neurone caché).

![Prédateur évolué tournant vers une proie](preuves-etape-5b/predateur-en-chasse.png)

**Une proie en fuite.** N° 537171, génération 253, herbivore (rayon 1,0), juste à côté du prédateur précédent. Son œil droit voit un danger (0,17, rien à gauche) : déplaceur droit à 1,00, gauche à 0,04, elle tourne à gauche, du côté opposé au danger ; sa trace montre une boucle d'esquive. Son cerveau a 48 câbles actifs et 10 neurones cachés.

![Proie évoluée s'écartant d'un prédateur](preuves-etape-5b/proie-en-fuite.png)

**La limite de la fuite : l'angle mort.** Même rejeu, 7:00:14. N° 532348, génération 250, herbivore sans mâchoire (rayon 1,0), 246 s, 73 granules mangées, 4 descendants. Un prédateur est juste derrière elle, mais ses deux yeux couvrent l'avant et les côtés, pas l'arrière : « dang. » vaut 0 des deux côtés. Elle ne fuit pas, elle tourne vers les granules qu'elle voit (« nour. » 0,39 et 0,32). Une proie ne fuit que ce qu'elle voit. On voit aussi les carnivores regroupés là où les proies sont nombreuses (en haut, en bas à droite). Attention : à 7 h, le plancher des prédateurs est encore actif (jusqu'à 8 h) ; dans cette réplique, les carnivores s'éteignent 63 min après la fin du plancher.

![Proie qui ne voit pas le prédateur derrière elle](preuves-etape-5b/proie-angle-mort.png)

Défauts d'affichage remarqués sur ces captures, non corrigés : le cône de vision de la créature sélectionnée déborde du monde (au-dessus en haut, sur la barre de lecture en bas) ; la barre de lecture recouvre le bas du monde ; dans un petit rejeu, « images/s » passe sous le bouton « Désélectionner ».

## 3. Démo

```
genofauna-lab evoluer --config config/predation.toml --duree 72000 --repliques 8 \
    --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 \
    --sortie target/pred-amorce                                                  # 248 s de temps réel
genofauna-lab evoluer --config config/predation.toml --duree 72000 --repliques 8 --sortie target/pred-spontane   # 304 s
genofauna-lab tournoi --dossier target/pred-amorce/replique-<n> --heures 20      # n = 1 à 8 (critère 2)
genofauna-lab tournoi --dossier target/pred-amorce/replique-1                    # et replique-3
python scripts/courbes-evolution.py target/pred-amorce docs/preuves-etape-5b/amorce
python scripts/courbes-evolution.py target/pred-spontane docs/preuves-etape-5b/spontane
```

### 3.1 Protocole amorcé (critère du jalon 1)

| Réplique | Carnivores : dernier relevé non nul | Carnivores réensemencés | Population finale (H/O/C) | Morsures | Morts tuées | Morts de faim | Énergie de la prédation | Proie 20 h ÷ proie 5a (`fuite`) | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 3 600 s | 374 | 39 / 0 / 0 | 3 833 | 39 | 9 226 | 2 141 | **1,56** | 5 % |
| 2 | 3 600 s | 374 | 32 / 0 / 0 | 3 597 | 49 | 8 935 | 2 080 | **1,62** | 3 % |
| 3 | 3 600 s | 381 | 37 / 0 / 0 | 3 154 | 28 | 8 966 | 1 742 | **1,68** | 6 % |
| 4 | 3 600 s | 380 | 35 / 0 / 0 | 3 251 | 30 | 9 484 | 1 798 | **1,75** | 6 % |
| 5 | 3 600 s | 375 | 45 / 0 / 0 | 3 687 | 32 | 8 670 | 2 031 | **2,01** | 5 % |
| 6 | 3 660 s | 364 | 35 / 0 / 0 | 4 971 | 57 | 8 859 | 2 817 | **1,73** | 5 % |
| 7 | 3 600 s | 375 | 36 / 0 / 0 | 3 733 | 41 | 9 232 | 2 101 | 1,37 | 6 % |
| 8 | 3 600 s | 363 | 34 / 0 / 0 | 4 892 | 42 | 9 254 | 2 691 | **1,57** | 4 % |

- **Critère 1, coexistence : 0 réplique sur 8.** Le plancher des carnivores tient leur nombre pendant la première heure, mais il en réensemence environ 370 par réplique : un prédateur vit en moyenne une cinquantaine de secondes. Aucune lignée de carnivores ne s'installe (aucun régime ≥ 0,3 après la première heure, sauf une créature dans la réplique 6), et les carnivores disparaissent à la fin du plancher, dans les 8 répliques.
- **Critère 2, fuite : 7 répliques sur 8** atteignent 1,5 (la 7 donne 1,37). Mais le prédateur de référence ne tue que 2 % des proies 5a et 3 à 6 % des proies de la fin : comme au premier passage, la proie de la fin vit plus longtemps surtout parce qu'elle se nourrit mieux, pas parce qu'elle fuit.

Matrices de `tournoi` (part des proies tuées ; une seule colonne, faute de carnivore à chaque époque) et durée de vie rapportée à la proie 5a (538,8 s) :

| Proie | Réplique 1 : tuées | Réplique 1 : ÷ 5a | Réplique 3 : tuées | Réplique 3 : ÷ 5a |
| --- | --- | --- | --- | --- |
| proie 5a | 2 % | 1,00 | 2 % | 1,00 |
| proie 4 h | 4 % | 1,69 | 3 % | 1,51 |
| proie 8 h | 4 % | 1,19 | 4 % | 1,73 |
| proie 12 h | 4 % | 1,47 | 5 % | 1,67 |
| proie 16 h | 7 % | 1,46 | 4 % | 1,81 |
| proie 20 h | 5 % | 1,56 | 6 % | 1,68 |

### 3.2 Protocole spontané (exploratoire)

| Réplique | Omnivores ou carnivores apparus | Régime moyen maximal | Morsures | Morts tuées | Réensemencements | Fin |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | aucun | 0,034 | 0 | 0 | 145 | complète, 35 créatures |
| 2 | aucun | 0,003 | 0 | 0 | 167 | **éteinte à 1 999 s** |
| 3 | aucun | 0,107 | 0 | 0 | 132 | complète, 42 |
| 4 | aucun | 0,073 | 0 | 0 | 124 | complète, 44 |
| 5 | aucun | 0,069 | 0 | 0 | 128 | complète, 42 |
| 6 | aucun | 0,062 | 0 | 0 | 129 | complète, 46 |
| 7 | aucun | 0,080 | 0 | 0 | 157 | complète, 32 |
| 8 | aucun | 0,105 | 29 | 0 | 134 | complète, 49 |

- **La prédation n'émerge dans aucune réplique**, et il n'y a presque plus de morsures : toutes les créatures gardent le rayon minimal (1,0) ; avec le rapport 0,8, une mâchoire ne sert qu'à une créature de rayon ≥ 1,25. Le premier pas vers la prédation demande donc de grossir, ce qui coûte, sans aucun gain tant qu'on ne mord pas.
- La réplique 2 s'éteint au démarrage (1 999 s), comme cela arrivait à l'étape 5a avec peu d'énergie : le choix A change aussi ce que voit le canal petite créature (les créatures de même taille n'y apparaissent plus), donc le cours de chaque réplique.
- **Canal danger** : toutes les créatures ont au moins un câble actif partant de chaque canal ; avec 8 à 39 câbles actifs en moyenne pour 6 entrées, cela ne prouve pas qu'elles réagissent au danger.
- **Taille des proies** : le rayon moyen des herbivores reste au minimum (1,00 à 1,03).

### 3.3 Courbes (deuxième passage)

Dans `docs/preuves-etape-5b/amorce/` et `docs/preuves-etape-5b/spontane/` : population par classe (`population-herbivores.svg`, `-omnivores.svg`, `-carnivores.svg`), régime moyen (`regime-moyen.svg`), répartition du régime au fil des heures (`regime-repartition.svg`), rayon des herbivores (`rayon-herbivores.svg`), et les courbes de l'étape 5a (câbles, neurones, granules par minute, population, rayon).

### 3.5 Troisième passage (choix C et D)

Mêmes commandes, avec en plus `rendement_predation` = 0,9 et le prédateur amorcé au régime 0,7. Le protocole spontané donne exactement les mêmes résultats qu'au deuxième passage (sans morsure, le rendement ne joue pas).

| Réplique | Carnivores réensemencés (1re heure) | Population finale (H/O/C) | Morsures | Morts tuées | Proie 20 h ÷ proie 5a | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 364 | 37 / 0 / 0 | 4 639 | 53 | **1,82** | 4 % |
| 2 | 384 | 41 / 0 / 0 | 2 621 | 22 | **1,92** | 4 % |
| 3 | 368 | 37 / 0 / 0 | 4 418 | 41 | **1,51** | 4 % |
| 4 | 373 | 43 / 0 / 0 | 3 801 | 33 | **2,11** | 6 % |
| 5 | 371 | 35 / 0 / 0 | 3 908 | 38 | 1,37 | 2 % |
| 6 | 369 | 35 / 0 / 0 | 4 058 | 39 | 1,42 | 4 % |
| 7 | 361 | 38 / 0 / 0 | 4 496 | 64 | **1,52** | 4 % |
| 8 | 377 | 36 / 0 / 0 | 3 479 | 31 | 1,42 | 0 % |

- **Coexistence : 0 réplique sur 8**, comme avant : les carnivores vivent toujours une cinquantaine de secondes et disparaissent à la fin du plancher (3 600 s).
- **Critère 2 : 5 répliques sur 8** (proie 5a : 522,1 s, 2 % tuées), toujours avec 0 à 6 % de proies tuées.

Sondes avec `fuite` (proie 5a, 10 graines, rien de changé dans le dépôt) :

| Monde de `fuite` | Prédateur | Proies tuées |
| --- | --- | --- |
| `comparaison-dure.toml` (200 × 200) | amorcé (force 1) | 2,0 % |
| idem | force des déplaceurs 1,5 | 3,0 % |
| idem | `force_morsure` 120 | 2,0 % |
| idem | `force_morsure` 300 | 3,5 % |
| même monde en 100 × 100 | amorcé | 6,5 % |
| idem | `force_morsure` 120 | 7,5 % |
| idem | `force_morsure` 300 | **25,5 %** |

Dans le grand monde, prédateurs et proies se croisent rarement, et les prédateurs meurent de faim en une cinquantaine de secondes : ni la vitesse ni la force de la morsure n'y changent grand-chose. Dans un monde plus petit, une morsure forte tue enfin : une morsure de 40 × 0,6 prend 0,8 par pas, et les collisions écartent la proie bien avant les quelque 2 s de contact qu'il faudrait pour la tuer.

### 3.6 Quatrième passage (choix G, E et H)

Mêmes commandes, avec en plus `force_morsure` = 300, `config/predation.toml` en 100 × 100 (30 000 d'énergie, même débit de nourriture) et `fuite`/`tournoi` dans `config/fuite.toml` (100 × 100). 

**Protocole amorcé :**

| Réplique | Carnivores au maximum | Carnivores : dernier relevé non nul | Carnivores réensemencés | Morts tuées | Population finale (H/O/C) | Proie 20 h ÷ proie 5a | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 26 | 3 720 s | 175 | 410 | 43 / 0 / 0 | 1,42 | 47 % |
| 2 | 25 | 3 660 s | 164 | 436 | 42 / 0 / 0 | **1,84** | 21 % |
| 3 | 25 | 3 780 s | 151 | 480 | 46 / 0 / 0 | **2,07** | 22 % |
| 4 | 20 | 3 840 s | 160 | 502 | 42 / 0 / 0 | **2,17** | 18 % |
| 5 | 24 | 3 900 s | 141 | 524 | 38 / 0 / 0 | **2,09** | 14 % |
| 6 | 16 | 3 720 s | 177 | 425 | 53 / 0 / 0 | **1,99** | 16 % |
| 7 | 22 | 3 660 s | 181 | 452 | 43 / 0 / 0 | **2,16** | 13 % |
| 8 | 20 | 3 780 s | 195 | 419 | 35 / 0 / 0 | **1,97** | 25 % |

- **Critère 1, coexistence : 0 réplique sur 8.** Les prédateurs prospèrent d'abord : 16 à 26 carnivores dans les premières minutes, des naissances, 400 à 520 proies tuées. Puis ils surexploitent les proies, retombent au plancher (5), et disparaissent 1 à 5 minutes après sa fin. Le plancher en réensemence environ 160 par réplique (contre 370 avant G et H). Quelques omnivores apparaissent (1 ou 2 à la fois), sans durer.
- **Critère 2, fuite : 7 répliques sur 8** (la 1 donne 1,42). La mesure a maintenant un sens : le prédateur de référence tue **26 %** des proies 5a (durée de vie 589,8 s), mais seulement **13 à 25 %** des proies de la fin dans 7 répliques. Les proies évoluées échappent donc mieux au prédateur.

Matrices de `tournoi` (part des proies tuées ; une seule colonne, faute de carnivore aux heures 4 à 20) et durée de vie rapportée à la proie 5a :

| Proie | Réplique 1 : tuées | Réplique 1 : ÷ 5a | Réplique 3 : tuées | Réplique 3 : ÷ 5a |
| --- | --- | --- | --- | --- |
| proie 5a | 26 % | 1,00 | 26 % | 1,00 |
| proie 4 h | 25 % | 1,90 | 24 % | 2,00 |
| proie 8 h | 21 % | 1,77 | 18 % | 2,01 |
| proie 12 h | 22 % | 1,97 | 22 % | 2,06 |
| proie 16 h | 30 % | 1,75 | 26 % | 1,88 |
| proie 20 h | 47 % | 1,42 | 22 % | 2,07 |

**Protocole spontané :** toujours aucune prédation (aucun régime ≥ 0,3), aucune réplique éteinte (population finale 44 à 56), presque aucune morsure (66 dans la réplique 7, 0 ailleurs). Le rayon des herbivores reste au minimum (1,00).

### 3.7 Cinquième passage (choix I et J)

Mêmes commandes que le quatrième passage, avec en plus 5 prédateurs parmi 95 proies au départ (au lieu de 10 parmi 90) et `cout_machoire` = 0,1 (au lieu de 0,3). Temps réel : 163 s (amorcé), 220 s (spontané).

**Protocole amorcé :**

| Réplique | Carnivores au maximum | Carnivores : dernier relevé non nul | Carnivores réensemencés | Morts tuées | Population finale (H/O/C) | Proie 20 h ÷ proie 5a | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 9 | 3 660 s | 135 | 399 | 42 / 0 / 0 | **2,00** | 18 % |
| 2 | 7 | 3 660 s | 150 | 366 | 40 / 0 / 0 | **2,18** | 10 % |
| 3 | 14 | 3 600 s | 140 | 418 | 33 / 0 / 0 | **1,99** | 17 % |
| 4 | 14 | 3 720 s | 157 | 403 | 45 / 0 / 0 | **2,17** | 20 % |
| 5 | 22 | 3 960 s | 74 | 544 | 38 / 0 / 0 | **2,17** | 24 % |
| 6 | 13 | 3 660 s | 134 | 434 | 45 / 0 / 0 | **2,16** | 18 % |
| 7 | 13 | 3 720 s | 155 | 413 | 42 / 0 / 0 | **1,82** | 26 % |
| 8 | 14 | 3 720 s | 153 | 442 | 41 / 0 / 0 | **2,43** | 12 % |

- **Critère 1, coexistence : 0 réplique sur 8.** Les prédateurs grimpent moins haut qu'au quatrième passage (7 à 22 au lieu de 16 à 26), mais le plancher en réensemence presque autant (74 à 157, contre environ 160). Ils disparaissent toujours 0 à 6 minutes après la fin du plancher.
- **Critère 2, fuite : 8 répliques sur 8** (1,82 à 2,43). Avec la mâchoire moins chère, le prédateur de référence tue **27 %** des proies 5a (durée de vie 585,1 s), et 10 à 26 % des proies de la fin.

Matrices de `tournoi` (une seule colonne, faute de carnivore aux heures 4 à 20) :

| Proie | Réplique 1 : tuées | Réplique 1 : ÷ 5a | Réplique 3 : tuées | Réplique 3 : ÷ 5a |
| --- | --- | --- | --- | --- |
| proie 5a | 27 % | 1,00 | 27 % | 1,00 |
| proie 4 h | 19 % | 1,70 | 18 % | 1,89 |
| proie 8 h | 16 % | 1,96 | 17 % | 1,77 |
| proie 12 h | 30 % | 1,82 | 17 % | 1,44 |
| proie 16 h | 23 % | 1,90 | 18 % | 1,88 |
| proie 20 h | 18 % | 2,00 | 17 % | 1,99 |

**Protocole spontané :** toujours aucune prédation (aucun régime ≥ 0,3), aucune morsure, aucune réplique éteinte (population finale 38 à 55).

### 3.8 Sixième passage (choix L et K)

Mêmes commandes que le cinquième passage, avec en plus le prédateur amorcé au rayon 1,3 (au lieu de 1,5) et le plancher des prédateurs prolongé jusqu'à 4 h (au lieu d'1 h). Le prédateur amorcé est aussi le prédateur de référence de `fuite` : il tue maintenant **29 %** des proies 5a (durée de vie 604,5 s). Temps réel : 205 s (amorcé), 243 s (spontané).

**Protocole amorcé :**

| Réplique | Carnivores au maximum | Carnivores : dernier relevé non nul | Carnivores réensemencés (4 h) | Morts tuées | Population finale (H/O/C) | Proie 20 h ÷ proie 5a | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 23 | 14 400 s | 1 012 | 423 | 44 / 0 / 0 | **1,81** | 34 % |
| 2 | 11 | 14 400 s | 874 | 410 | 34 / 0 / 0 | **1,77** | 25 % |
| 3 | 21 | 14 520 s | 820 | 765 | 39 / 0 / 0 | **1,92** | 20 % |
| 4 | 12 | 14 400 s | 1 147 | 240 | 42 / 0 / 0 | **1,51** | 41 % |
| 5 | 12 | 14 400 s | 1 067 | 350 | 40 / 0 / 0 | **1,95** | 14 % |
| 6 | 21 | 14 460 s | 964 | 600 | 44 / 0 / 0 | **1,66** | 0 % |
| 7 | 21 | 14 400 s | 957 | 265 | 45 / 0 / 0 | **1,78** | 34 % |
| 8 | 17 | 14 460 s | 473 | 1 352 | 40 / 0 / 0 | **1,84** | 20 % |

- **Critère 1, coexistence (sans réensemencement après la 4e heure) : 0 réplique sur 8.** Les carnivores s'éteignent 0 à 2 minutes après la fin du plancher. Le plancher en réensemence 470 à 1 150 en 4 h (120 à 290 par heure, plus qu'au cinquième passage).
- **Critère 2, fuite : 8 répliques sur 8** (1,51 à 1,95).
- **Les proies grossissent pour échapper au prédateur.** Tant que les prédateurs sont là, le rayon moyen des herbivores monte jusqu'à 1,03 à 1,10 selon la réplique (1,00 ailleurs). Au-delà de 1,04 (1,3 × 0,8), le prédateur amorcé ne peut plus les mordre. Les meilleures proies de la 4e heure des répliques 1 et 3 ont un rayon de 1,09 et 1,07, et ne sont jamais tuées (0 % dans les matrices). Après la disparition des prédateurs, le rayon redescend à 1,00. Dans la réplique 6, la proie de la fin a encore un rayon de 1,05 : 0 % tuée.

Matrices de `tournoi` (part des proies tuées et durée de vie rapportée à la proie 5a ; le meilleur prédateur de la 4e heure est le clone du prédateur amorcé, la colonne est donc identique à celle du prédateur de référence) :

| Proie | Réplique 1 : tuées | Réplique 1 : ÷ 5a | Réplique 3 : tuées | Réplique 3 : ÷ 5a |
| --- | --- | --- | --- | --- |
| proie 5a | 29 % | 1,00 | 29 % | 1,00 |
| proie 4 h | 0 % | 1,40 | 0 % | 1,11 |
| proie 8 h | 22 % | 1,74 | 42 % | 1,21 |
| proie 12 h | 35 % | 1,68 | 21 % | 1,67 |
| proie 16 h | 21 % | 1,79 | 27 % | 1,91 |
| proie 20 h | 34 % | 1,81 | 20 % | 1,92 |

**Protocole spontané :** mêmes résultats qu'au cinquième passage (ni le prédateur amorcé ni la durée du plancher n'y jouent) : aucune prédation, aucune morsure, aucune extinction.

### 3.9 Septième passage (choix N)

Mêmes commandes que le sixième passage, avec le prédateur amorcé (et de référence) de nouveau au rayon 1,5 ; le plancher des prédateurs dure toujours 4 h. Le prédateur de référence tue **27 %** des proies 5a (durée de vie 585,1 s). Seul le protocole amorcé a été relancé (160 s) : le protocole spontané n'utilise ni ce génome ni ce plancher, ses résultats sont ceux du §3.8. 

**Protocole amorcé :**

| Réplique | Carnivores au maximum | Carnivores : dernier relevé non nul | Carnivores réensemencés (4 h) | Morts tuées | Population finale (H/O/C) | Proie 20 h ÷ proie 5a | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 9 | 14 400 s | 737 | 1 217 | 43 / 0 / 0 | **2,12** | 14 % |
| 2 | 8 | 14 520 s | 703 | 1 290 | 39 / 0 / 0 | **1,82** | 21 % |
| 3 | 14 | 14 460 s | 737 | 1 256 | 41 / 0 / 0 | **2,10** | 18 % |
| 4 | 14 | 14 520 s | 697 | 1 357 | 40 / 0 / 0 | **2,11** | 15 % |
| 5 | 22 | 14 820 s | 453 | 1 600 | 37 / 0 / 0 | **2,00** | 22 % |
| 6 | 13 | 14 580 s | 651 | 1 404 | 44 / 0 / 0 | **2,18** | 26 % |
| 7 | 13 | 14 520 s | 605 | 1 484 | 37 / 0 / 0 | **1,72** | 28 % |
| 8 | 14 | 14 520 s | 696 | 1 316 | 35 / 0 / 0 | **1,75** | 37 % |

- **Critère 1, coexistence (sans réensemencement après la 4e heure) : 0 réplique sur 8.** Les carnivores s'éteignent 0 à 7 minutes après la fin du plancher. Ils tuent bien plus qu'au rayon 1,3 (1 200 à 1 600 proies), mais le plancher doit encore en réensemencer 450 à 740 en 4 h (110 à 185 par heure).
- **Critère 2, fuite : 8 répliques sur 8** (1,72 à 2,18).
- **Les proies ne peuvent plus échapper par la taille** : leur rayon moyen ne monte qu'à 1,02 à 1,07, loin de 1,2. Elles fuient : la proie de la 4e heure, encore proche de la proie 5a, est peu tuée dans les fuites (3 % et 13 %) mais vit à peine plus longtemps (1,11 et 1,34) ; dès la 8e heure, elles vivent environ 2 fois plus longtemps que la proie 5a.

Matrices de `tournoi` (le meilleur prédateur de la 4e heure est le clone du prédateur amorcé, d'où deux colonnes identiques) :

| Proie | Réplique 1 : tuées | Réplique 1 : ÷ 5a | Réplique 3 : tuées | Réplique 3 : ÷ 5a |
| --- | --- | --- | --- | --- |
| proie 5a | 27 % | 1,00 | 27 % | 1,00 |
| proie 4 h | 3 % | 1,11 | 13 % | 1,34 |
| proie 8 h | 10 % | 1,96 | 26 % | 2,00 |
| proie 12 h | 18 % | 1,95 | 20 % | 1,84 |
| proie 16 h | 20 % | 1,88 | 20 % | 2,07 |
| proie 20 h | 14 % | 2,12 | 18 % | 2,10 |

### 3.10 Huitième passage (choix S et O)

Mêmes commandes que le septième passage, avec `config/predation.toml` à 10 granules par seconde (au lieu de 5) et 60 000 d'énergie, et la règle des charognes : une granule de carcasse donne `energie × ((1 − regime) + regime × rendement_predation)`. Le prédateur de référence tue toujours **27 %** des proies 5a (585,1 s). Temps réel : 440 s (amorcé), 672 s (spontané).

**Protocole amorcé :**

| Réplique | Carnivores au maximum | Carnivores : dernier relevé non nul | Carnivores réensemencés (4 h) | Morts tuées | Population finale (H/O/C) | Proie 20 h ÷ proie 5a | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 22 | 15 300 s | 124 | 2 902 | 105 / 0 / 0 | **2,12** | 18 % |
| 2 | 22 | 14 640 s | 234 | 3 116 | 100 / 0 / 0 | **2,06** | 26 % |
| 3 | 20 | 16 380 s | 160 | 3 926 | 89 / 0 / 0 | **2,08** | 14 % |
| 4 | 26 | 14 520 s | 300 | 3 133 | 100 / 0 / 0 | **2,16** | 18 % |
| 5 | 24 | 14 460 s | 213 | 2 880 | 92 / 0 / 0 | **2,04** | 18 % |
| 6 | 34 | 16 260 s | 110 | 4 019 | 61 / 0 / 0 | 0,89 | 27 % |
| 7 | 19 | 14 640 s | 279 | 3 172 | 97 / 0 / 0 | **1,77** | 31 % |
| 8 | 40 | 14 760 s | 79 | 4 099 | 88 / 0 / 0 | **2,19** | 12 % |

- **Critère 1, coexistence : 0 réplique sur 8**, mais nettement plus près. Le plancher ne réensemence plus que 79 à 300 carnivores en 4 h (20 à 75 par heure, contre 110 à 185 au septième passage). Les carnivores montent jusqu'à 19 à 40, et dans 3 répliques ils tiennent seuls 15 à 33 minutes après la fin du plancher (5 à 13 vivants dans les répliques 3 et 6), avant de s'éteindre.
- **Critère 2, fuite : 7 répliques sur 8** (la 6 donne 0,89).
- **Les prédateurs évoluent enfin.** Le meilleur prédateur de la 4e heure n'est plus le clone du prédateur amorcé. Dans la réplique 1, il a un rayon de 1,41, une mâchoire de 0,67, un régime de 0,82, 5 câbles et 2 neurones cachés ; il tue **42 %** des proies 5a (27 % pour le prédateur de référence). Dans la réplique 3, son câblage a changé (4 câbles) et il tue 62 % des proies de la 4e heure.
- **Les proies grossissent de nouveau un peu** (rayon moyen jusqu'à 1,04 à 1,15) et sont 2 fois plus nombreuses (environ 100).

Matrices de `tournoi` (la colonne « 4 h » est le meilleur prédateur évolué de la 4e heure) :

| Proie | Réplique 1 : tuées (référence / 4 h) | Réplique 1 : ÷ 5a | Réplique 3 : tuées (référence / 4 h) | Réplique 3 : ÷ 5a |
| --- | --- | --- | --- | --- |
| proie 5a | 27 % / 42 % | 1,00 | 27 % / 24 % | 1,00 |
| proie 4 h | 2 % / 19 % | 1,37 | 15 % / 62 % | 1,48 |
| proie 8 h | 18 % / 55 % | 2,19 | 15 % / 62 % | 2,17 |
| proie 12 h | 14 % / 38 % | 2,28 | 18 % / 46 % | 1,70 |
| proie 16 h | 26 % / 51 % | 2,04 | 27 % / 66 % | 1,85 |
| proie 20 h | 18 % / 44 % | 2,12 | 14 % / 52 % | 2,08 |

**Protocole spontané :** toujours aucune prédation (aucun régime ≥ 0,3), quelques morsures dans 2 répliques (55 et 68), aucune extinction ; population finale 113 à 150.

### 3.11 Neuvième passage (choix T et U)

Mêmes commandes que le huitième passage, avec `config/predation.toml` à 20 granules par seconde (au lieu de 10) et 120 000 d'énergie, et le plancher des prédateurs prolongé jusqu'à 8 h (au lieu de 4 h). Temps réel : 1 197 s (amorcé), 2 035 s (spontané). Les courbes de `docs/preuves-etape-5b/` sont celles de ce passage.

**Protocole amorcé :**

| Réplique | Carnivores au maximum | Carnivores : dernier relevé non nul | Carnivores réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Proie 20 h ÷ proie 5a | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 57 | 29 400 s | 178 | 11 756 | 189 / 0 / 0 | **2,14** | 17 % |
| 2 | 52 | 31 680 s | 94 | 15 810 | 156 / 0 / 0 | **2,11** | 2 % |
| 3 | 56 | 31 080 s | 77 | 13 745 | 181 / 0 / 0 | **1,98** | 19 % |
| 4 | 51 | 29 760 s | 80 | 14 928 | 166 / 0 / 0 | **1,83** | 22 % |
| 5 | 73 | 30 120 s | 72 | 13 765 | 159 / 0 / 0 | **1,88** | 27 % |
| 6 | 52 | 29 100 s | 161 | 13 050 | 157 / 0 / 0 | **1,93** | 18 % |
| 7 | 53 | 29 340 s | 158 | 16 177 | 162 / 0 / 0 | **2,05** | 24 % |
| 8 | 57 | 32 520 s | 69 | 18 457 | 146 / 0 / 0 | **1,80** | 18 % |

- **Critère 1, coexistence (sans réensemencement après la 8e heure) : 0 réplique sur 8.** Le plancher ne réensemence plus que 69 à 178 carnivores en 8 h (9 à 22 par heure). Les carnivores montent jusqu'à 51 à 73 et tiennent seuls 5 à 62 minutes après la fin du plancher (plus de 30 min dans 4 répliques).
- **Proies et prédateurs oscillent**, comme dans le modèle classique de Lotka-Volterra. Exemple, réplique 2 entre 7 h et 9 h : 11, 29, 38, puis 18, 15, 6 carnivores, pendant que les herbivores passent de 94 à 63 puis remontent à 97. Les prédateurs s'éteignent dans un creux de ces oscillations, quand il n'en reste que quelques-uns.
- **Critère 2, fuite : 8 répliques sur 8** (1,80 à 2,14).
- **Les prédateurs évoluent** : ceux des 4e et 8e heures sont plus petits (rayon 1,27 à 1,39), avec plus de câbles (7 à 9), une mâchoire de 0,51 à 0,65 et un régime de 0,74 à 0,92 ; ils tuent 25 à 36 % des proies 5a, et jusqu'à 84 % des proies de la 12e heure (réplique 3).
- **Les proies grossissent pendant le plancher** (rayon moyen jusqu'à 1,09 à 1,29) ; les meilleures proies des 4e et 8e heures sont rarement tuées (0 à 16 %), mais leur gros corps coûte cher : dans le monde de `fuite`, plus pauvre, elles vivent moins longtemps que la proie 5a (0,70 à 0,84). Après la disparition des prédateurs, le rayon redescend à 1,00.

Matrices de `tournoi` (part des proies tuées par le prédateur de référence, puis par les meilleurs prédateurs des heures 4 et 8 ; durée de vie face au prédateur de référence) :

| Proie | Réplique 1 : tuées (réf. / 4 h / 8 h) | Réplique 1 : ÷ 5a | Réplique 3 : tuées (réf. / 4 h / 8 h) | Réplique 3 : ÷ 5a |
| --- | --- | --- | --- | --- |
| proie 5a | 27 / 25 / 34 % | 1,00 | 27 / 36 / 36 % | 1,00 |
| proie 4 h | 8 / 1 / 4 % | 0,78 | 8 / 0 / 0 % | 0,84 |
| proie 8 h | 16 / 2 / 4 % | 0,70 | 6 / 12 / 14 % | 0,80 |
| proie 12 h | 16 / 32 / 33 % | 2,18 | 23 / 84 / 62 % | 2,11 |
| proie 16 h | 23 / 26 / 36 % | 1,93 | 24 / 79 / 71 % | 2,10 |
| proie 20 h | 17 / 42 / 55 % | 2,14 | 19 / 50 / 59 % | 1,98 |

**Protocole spontané :** toujours aucune prédation (aucun régime ≥ 0,3) ; quelques morsures (0 à 460) ; population finale 317 à 384, près du maximum de 400.

### 3.12 Dixième passage (choix W)

```
genofauna-lab evoluer --config config/predation-grand.toml --duree 72000 --repliques 8     --population-depart genomes/proies-5a.json:380 --population-depart genomes/predateur-amorce.json:20     --sortie target/pred-grand                                                   # 5 150 s de temps réel
genofauna-lab tournoi --dossier target/pred-grand/replique-<n> --heures 20       # n = 1 à 8
genofauna-lab tournoi --dossier target/pred-grand/replique-1                     # et replique-3
python scripts/courbes-evolution.py target/pred-grand docs/preuves-etape-5b/grand
```

Le monde du neuvième passage en 200 × 200, avec la même densité : 80 granules par seconde, 480 000 d'énergie, 2 000 granules initiales, populations 400 / 80 / 1 600, au moins 20 carnivores pendant le plancher de 8 h, et 380 proies et 20 prédateurs au départ. Seul le protocole amorcé a été relancé. Courbes : `docs/preuves-etape-5b/grand`.

| Réplique | Carnivores au maximum | Carnivores : dernier relevé non nul | Survie sans plancher | Carnivores réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Proie 20 h ÷ proie 5a | Proies 20 h tuées |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 214 | 33 240 s | 74 min | 343 | 55 199 | 815 / 0 / 0 | **1,88** | 20 % |
| 2 | 201 | 42 900 s | **3 h 55** | 300 | 77 453 | 748 / 0 / 0 | **1,69** | 22 % |
| 3 | 188 | 33 360 s | 76 min | 313 | 55 750 | 895 / 0 / 0 | **1,80** | 11 % |
| 4 | 209 | 31 020 s | 37 min | 620 | 52 954 | 876 / 0 / 0 | **1,75** | 30 % |
| 5 | 188 | 30 180 s | 23 min | 398 | 45 708 | 866 / 0 / 0 | **1,99** | 12 % |
| 6 | 194 | 33 180 s | 73 min | 679 | 47 256 | 915 / 0 / 0 | **1,88** | 21 % |
| 7 | 185 | 34 260 s | 91 min | 1 275 | 44 199 | 1 060 / 0 / 0 | **1,75** | 18 % |
| 8 | 198 | 32 700 s | 65 min | 317 | 56 205 | 768 / 0 / 0 | **1,89** | 22 % |

- **Critère 1, coexistence : 0 réplique sur 8.** Les prédateurs tiennent plus longtemps seuls qu'au neuvième passage (23 min à 3 h 55, environ 1 h 15 en médiane, contre 5 à 62 min), mais s'éteignent toujours. Par unité de surface, le plancher en réensemence autant qu'au neuvième passage.
- **Critère 2, fuite : 8 répliques sur 8** (1,69 à 1,99).
- **Les prédateurs évolués sont redoutables** : le meilleur prédateur de la 8e heure tue 60 % (réplique 1) et 74 % (réplique 3) des proies 5a, contre 27 % pour le prédateur de référence.
- **Les proies grossissent pendant le plancher** (rayon moyen jusqu'à 1,09 à 1,30) : les meilleures proies de la 8e heure ne sont jamais tuées (0 %), puis le rayon redescend.

Matrices de `tournoi` (part des proies tuées par le prédateur de référence, puis par les meilleurs prédateurs des heures 4 et 8 ; durée de vie face au prédateur de référence) :

| Proie | Réplique 1 : tuées (réf. / 4 h / 8 h) | Réplique 1 : ÷ 5a | Réplique 3 : tuées (réf. / 4 h / 8 h) | Réplique 3 : ÷ 5a |
| --- | --- | --- | --- | --- |
| proie 5a | 27 / 52 / 60 % | 1,00 | 27 / 25 / 74 % | 1,00 |
| proie 4 h | 4 / 12 / 18 % | 0,65 | 20 / 14 / 64 % | 1,40 |
| proie 8 h | 3 / 0 / 0 % | 0,94 | 20 / 0 / 0 % | 1,48 |
| proie 12 h | 18 / 47 / 66 % | 1,96 | 21 / 45 / 68 % | 1,67 |
| proie 16 h | 18 / 52 / 73 % | 1,99 | 20 / 34 / 63 % | 1,85 |
| proie 20 h | 20 / 44 / 64 % | 1,88 | 11 / 7 / 58 % | 1,80 |

### 3.4 Premier passage (avant les choix A et B)

Mêmes commandes, `rapport_taille_max` = 1 et sans plancher des carnivores :

- amorcé : les 10 prédateurs disparaissent dans les 2 premières minutes des 8 répliques (coexistence 0/8) ; critère 2 atteint dans 2 répliques sur 8 (1,26 à 1,87), avec 2 à 6 % de proies tuées ;
- spontané : aucun régime ≥ 0,3 ; des herbivores à mâchoire mordent (2 766 à 112 284 morsures, 15 à 278 morts tuées) sans en tirer presque rien ;
- sonde sur les 150 premières secondes (graines 1 à 4) : les prédateurs meurent surtout de faim, entre 40 et 60 s ; 25 à 40 % de leurs morsures touchent un autre prédateur, et 1 à 2 prédateurs sur 10 sont tués par un autre ; ils tuent 1 à 4 proies.

## 4. Hypothèses, choix et décision du porteur du projet

Dix passages (choix A à W). Le critère 2 est atteint. La prédation fonctionne : prédateurs évolués, oscillations, course aux armements (proies qui fuient et grossissent, prédateurs qui deviennent plus efficaces). Mais dans un monde ouvert et homogène, les prédateurs finissent toujours par s'éteindre, même par centaines (jusqu'à 214) et même s'ils tiennent jusqu'à 4 h seuls. Hypothèses :

1. **Un monde homogène est instable** : c'est le résultat classique de Gause (années 1930) et de Huffaker (1958). Sans refuge ni zones séparées, les prédateurs vident les proies d'une région puis s'effondrent ; la taille du monde retarde l'extinction sans l'empêcher.
2. **Spontané : le chemin vers la prédation reste fermé** (§3.11).

Choix restants, à décider :

- **5c.** Clore la 5b et ouvrir une étape « Refuges » : obstacles fixes avec des passages assez étroits pour les proies mais pas pour les prédateurs (plus gros), éventuellement des zones de nourriture inégales. Document d'étape et plan à écrire d'abord.
- **F.** Clore la 5b sans suite immédiate sur la coexistence.

**Décision (9 décembre 2026)** : choix 5c, élargi par une idée du porteur du projet. L'étape 5b est close sur ses critères : fuite atteinte, coexistence non atteinte et rapportée ; les captures du critère 9 sont au §2.3. L'étape 5c devient « Climat et refuges » et commence par **un gradient nord-sud de nourriture seul** : nourriture rare au nord, plus abondante au sud. Deux questions : les génomes du nord et du sud divergent-ils, et le nord pauvre sert-il de refuge aux proies, ce qui permettrait la coexistence ? Le coût du froid (règle de Bergmann) et les obstacles (Huffaker) ne viendront qu'ensuite, si le gradient ne suffit pas. `docs/Etape-5c.md` et un plan sont écrits avant tout code.

## 5. Commits et documents

| Commit | Contenu |
| --- | --- |
| `f6d1097` | Préalables : `comparer --duree`, `comparaison-dure.toml`, plancher par classe |
| `e28ef97` | Mâchoire, régime, `[predation]`, canaux petite créature et danger |
| `fa5259a`, `efe64ce` | Digestion selon le régime, morsures, morts tuées |
| `49da4d9`, `5e8fb51`, `9ac10ea` | Rejeu version 3, visionneuse |
| `feb77da` | Atelier : `--population-depart`, `fuite`, `tournoi`, colonnes de `stats.csv` |
| `c6a34f9` | Démo, courbes, rapport, SPEC, GLOSSAIRE, DECISIONS, README |
| `e48fd61` | Choix A et B, deuxième passage de la démo |
| `4a64383` | Choix C et D, troisième passage de la démo |
| `f612c69` | Choix G, E et H, quatrième passage de la démo |
| `f96fd8d` | Choix I et J, cinquième passage de la démo |
| `4782a2a` | Choix L et K, sixième passage de la démo |
| `1b2dc9b` | Choix N, septième passage de la démo |
| `302b359` | Choix S et O (charognes), huitième passage de la démo |
| `f995194` | Choix T et U, neuvième passage de la démo |
| `a8dc651` | Choix W (`config/predation-grand.toml`), dixième passage de la démo |
| `8fd635a` | Clôture : décision 5c « Climat et refuges » (§4), `ROADMAP.md`, `DECISIONS.md` |
| `4a8357e` | Captures d'un prédateur en chasse et d'une proie en fuite (§2.3) |
| ce commit | Capture d'une proie avec un prédateur dans son angle mort (§2.3) |

Documents mis à jour : `docs/SPEC.md` (section « Étape 5b »), `docs/GLOSSAIRE.md` (10 termes), `docs/FORMAT-REJEU.md` (version 3), `docs/DECISIONS.md`, `README.md`, `scripts/courbes-evolution.py` (courbes par classe et répartition du régime).
