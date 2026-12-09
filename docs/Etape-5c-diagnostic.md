# Genofauna — Étape 5c, troisième passage : diagnostic du bilan des prédateurs

Document de cadrage, **à valider par le porteur du projet avant tout code**. Il fait suite à `docs/PREUVES-ETAPE-5c.md` §3.4.

## 1. Objectif

Dans trois passages (gradient, grand monde, fourrés), les carnivores s'éteignent après la fin du plancher, **alors que 87 à 121 herbivores vivent encore**. Les proies ne sont donc jamais en danger : c'est l'économie des prédateurs qui ne tient pas. Avant de toucher à une règle, on veut savoir **où passe leur énergie et pourquoi ils meurent**.

Ce passage **ne change aucune règle du monde**. Il ajoute des compteurs, mesure, et rapporte. Le réglage éventuel sera soumis ensuite, chiffres à l'appui.

## 2. Ce que disent déjà les données (sans code)

Les `stats.csv` de la démo des fourrés donnent, minute par minute, le nombre de proies tuées, l'énergie de prédation assimilée et les populations. Le tableau suit les tranches du nombre d'herbivores dans le monde, toutes répliques confondues :

| Herbivores dans le monde | Temps passé (carnivores × minutes) | Proies tuées par carnivore et par minute | Énergie gagnée par carnivore et par seconde |
| --- | --- | --- | --- |
| 25 à 49 | 3 644 | 1,58 | 1,30 |
| 50 à 74 | 16 318 | 1,78 | 1,48 |
| 75 à 99 | 22 872 | 1,97 | 1,51 |
| 100 à 124 | 14 227 | 1,93 | 1,35 |

À comparer aux dépenses, par seconde, d'un prédateur-amorce :

| Poste | Dépense par seconde |
| --- | --- |
| corps | 0,50 |
| yeux | 0,14 |
| mâchoire | 0,06 |
| cerveau | 0,01 |
| déplaceurs | de 0 à 1,0 selon la poussée |
| **total** | **de 0,7 à 1,7** |

S'y ajoutent les naissances : 80 par petit (50 de réserve, 20 de corps, 10 de coût).

Trois constats :

1. **Le carnivore moyen est à peu près à l'équilibre.** Il gagne environ 1,4 par seconde et en dépense de 0,7 à 1,7, plus ses petits. Rien n'indique un déficit général.
2. **Le gain ne dépend presque pas du nombre de proies** : de 1,3 à 1,5 par seconde, que le monde compte 30 ou 120 herbivores. Il n'y a donc pas de « réponse fonctionnelle » au sens des écologues, où le prédateur mangerait moins quand les proies se raréfient.
3. **Pourtant, ils meurent.** La moyenne cache donc quelque chose. Trois pistes, qui ne s'excluent pas :
   - **l'inégalité** : quelques bons chasseurs prennent tout et se reproduisent, les autres meurent de faim ;
   - **les petits** : chaque naissance coûte 80 au parent, et des parents qui se reproduisent dès 100 de réserve laissent peut-être des petits trop pauvres pour atteindre leur première proie ;
   - **la concurrence entre prédateurs** : quand ils sont nombreux, ils se volent les proies, et la population s'effondre d'un coup au lieu de baisser doucement.

Les compteurs actuels ne permettent pas de trancher. D'où le diagnostic.

## 3. Les compteurs (dans le cœur, sans effet sur la simulation)

Chaque créature tient un **bilan d'énergie**, depuis sa naissance, en millièmes exacts comme le reste de l'énergie :

| Compteur | Contenu |
| --- | --- |
| `gagne_proies` | Énergie assimilée en mordant des créatures |
| `gagne_carcasses` | Énergie assimilée en mangeant des granules de carcasse |
| `gagne_plantes` | Énergie assimilée en mangeant des granules ordinaires |
| `depense_corps`, `depense_yeux`, `depense_cerveau`, `depense_machoire`, `depense_deplaceurs` | Dépenses de chaque poste |
| `donne_aux_petits` | Énergie versée pour ses naissances (réserve et corps du petit, coût de reproduction) |
| `pas_dernier_repas_proie` | Pas de sa dernière morsure qui a rapporté de l'énergie |

À la mort de la créature, le monde garde aussi :
- **l'âge** et la **cause** de la mort (faim ou tuée) ;
- le **nombre de proies mordables à portée de vue** : créatures de rayon au plus 0,8 fois le sien, à moins de la portée de son œil le plus long.

Un test vérifie que le bilan tombe juste : énergie de réserve à la naissance + gains − dépenses − dons aux petits = énergie de réserve à la mort, au millième près.

Trois garanties :
- **Aucune règle ne change.** Ces compteurs ne sont lus par aucune règle et ne font aucun tirage aléatoire.
- **Les empreintes ne changent pas.** Les compteurs ne sont pas dans l'empreinte. Les empreintes de référence le vérifient.
- **Aucune entrée-sortie dans le cœur.** Le monde garde les bilans des créatures mortes depuis le dernier relevé, et l'atelier vient les chercher.

## 4. Ce que l'atelier écrit

`evoluer` écrit, dans chaque réplique, un fichier `bilans-carnivores.csv` :
- **une ligne par carnivore mort**, avec l'heure, l'identifiant, la génération, le rayon, la taille de la mâchoire, l'âge, la cause de la mort, chacun des compteurs du §3 et les proies à portée au moment de la mort ;
- **une ligne par carnivore encore vivant à la fin**, avec la cause « vivant ».

Les herbivores et les omnivores ne sont pas écrits : ils sont trop nombreux et ne sont pas la question.

Un script, `scripts/bilan-predateurs.py`, en tire le rapport. Il ne demande que la bibliothèque standard de Python.
- **Distribution des bilans** : la part des carnivores qui ont gagné plus qu'ils n'ont dépensé, et la part des gains qui revient aux 10 % meilleurs chasseurs.
- **Postes de dépense** : la part de chacun, et la part donnée aux petits.
- **Premier repas** : le temps entre la naissance et la première proie, et la part des carnivores morts de faim avant d'en avoir mordu une.
- **Mort de faim** : le temps depuis la dernière proie, et le nombre de proies à portée de vue.
- **Effondrement** : les mêmes mesures sur les 30 dernières minutes avant l'extinction, comparées à la période du plancher.

## 5. Démo

On reprend le **protocole amorcé de `config/climat.toml`** (premier passage, gradient seul) : 95 proies-5a et 5 prédateurs-amorces, 8 répliques de 20 h. Les fourrés n'ont rien changé, donc on prend le monde le plus simple.

Les résultats de population doivent être **identiques** à ceux du §3.1 du rapport : mêmes graines, mêmes règles. C'est une vérification de plus que les compteurs n'ont rien changé. Calcul : environ 25 min.

Le rapport (§3.5 de `PREUVES-ETAPE-5c.md`) répond à une question : **pourquoi les carnivores meurent-ils alors que les proies sont là ?** Il propose ensuite un ou deux réglages, soumis au porteur du projet, sans les appliquer.

## 6. Tests

- Bilan exact : naissance + gains − dépenses − dons = énergie à la mort, pour toutes les créatures d'un monde avec prédation, évolution et carcasses.
- Les compteurs ne changent rien : empreintes de référence inchangées, et même empreinte qu'avant ce passage dans un monde avec prédation.
- Les proies à portée au moment de la mort : un cas construit à la main.
- `bilans-carnivores.csv` : une ligne par carnivore mort ou vivant à la fin, avec le bon en-tête. Avec 1 ou 8 répliques, les fichiers sont identiques.

## 7. Plan des commits

Un commit à la fois, avec ton « oui » avant chacun.

1. **Cœur : le bilan d'énergie** (environ 40 min) : compteurs, relevé des morts, tests, `SPEC.md`, `GLOSSAIRE.md` (Bilan d'énergie), `DECISIONS.md`.
2. **Atelier, démo et rapport** (environ 1 h 15, dont 25 min de calcul) : `bilans-carnivores.csv`, `scripts/bilan-predateurs.py`, `README.md`, démo, rapport §3.5 avec les réglages proposés.

## 8. Hors périmètre

- Tout changement de règle ou de paramètre du monde : il sera proposé après le diagnostic.
- Les bilans des herbivores et des omnivores.
- Le rejeu et la visionneuse : aucun changement.

## 9. Choix soumis au porteur du projet

1. **Diagnostic avant tout réglage**, sans règle changée.
2. **Démo sur `config/climat.toml`**, le monde du premier passage, sans les fourrés.
3. **Bilans des seuls carnivores** dans le fichier.
