# Genofauna

Moteur de faune virtuelle évolutive : des créatures crédibles, surprenantes et légères, décrites par un génome (corps + cerveau), créées par évolution dans un atelier hors ligne puis exécutées dans Unity.

Vision et feuille de route : [docs/Fiche-projet-Genofauna.md](docs/Fiche-projet-Genofauna.md), [docs/ROADMAP.md](docs/ROADMAP.md).

## Organisation

| Dossier | Contenu |
| --- | --- |
| `crates/genofauna-core` | Le cœur : génome, cerveau, règles du monde (bibliothèque sans entrées-sorties) |
| `crates/genofauna-lab` | L'atelier : exécutable en ligne de commande qui lance les simulations |
| `crates/genofauna-ffi` | Le pont vers Unity : bibliothèque native à interface C (en-tête dans `include/genofauna.h`) |
| `config/` | Paramètres du monde (TOML) : `monde-defaut.toml`, `comparaison.toml` (démo des étapes 3 et 4), `comparaison-dure.toml` (comparaison avec une nourriture plus rare, étape 5b), `evolution.toml` (évolution de l'étape 5a), `predation.toml` (évolution avec la prédation, monde dense de 100 × 100, étape 5b), `predation-grand.toml` (le même en 200 × 200, avec la même densité, étape 5b), `climat.toml` (le monde de `predation.toml` avec un gradient nord-sud de la nourriture, `gradient_nord_sud = 0.8`, étape 5c), `climat-grand.toml` (le même gradient dans le monde de `predation-grand.toml`, étape 5c), `climat-refuges.toml` (le monde de `climat.toml` avec 4 fourrés, refuges des petites proies, étape 5c), `climat-reserve.toml` (le monde de `climat.toml` où un parent garde 50 de réserve après une naissance, réglage R1 de l'étape 5c), `climat-abondance-x2.toml` et `climat-abondance-x3.toml` (le monde de `climat.toml` avec 2 ou 3 fois plus de nourriture, choix P de l'étape 5c), `climat-abondance-x2-morsure.toml` (le monde de `climat-abondance-x2.toml` où un carnivore mord jusqu'à 0,95 fois sa taille, essai de l'étape 5c), `climat-croissance.toml` (le monde de `climat-abondance-x2.toml` où les petits naissent à la moitié de leur taille et grandissent en 30 s, choix C de l'étape 5c), `climat-lignee.toml` (le monde de `climat-croissance.toml` où une créature ne mord pas sa lignée, choix 2 de l'étape 5c), `fuite.toml` (monde de `fuite` et `tournoi`, étape 5b), `rejeu-test.toml` (rejeu des tests Unity), `rejeu-test-croissance.toml` (le même avec la croissance des petits, rejeu de test de la croissance), `perf-visionneuse.toml` (mesure de fluidité de la visionneuse) |
| `docs/` | Spécifications, glossaire, journal des décisions |
| `scripts/` | Scripts utilitaires (compilation du plugin Unity, rejeu de test de la visionneuse) |
| `unity/GenofaunaViewer` | Projet Unity (visionneuse) |

## Prérequis

- Rust : la version est figée dans `rust-toolchain.toml` et installée automatiquement par `rustup`.
- Windows : Build Tools C++ de Visual Studio (charge de travail « Développement Desktop en C++ »).
- Unity 6.3 LTS (6000.3.30f1), pour la visionneuse.

## Commandes

```
cargo build                       # compile tout
cargo test --workspace            # lance tous les tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check

# L'atelier
cargo run -p genofauna-lab -- version
cargo run -p genofauna-lab --release -- run --config config/monde-defaut.toml --pas 100000
cargo run -p genofauna-lab --release -- determinisme --config config/monde-defaut.toml --pas 100000
cargo run -p genofauna-lab --release -- comparer --config config/comparaison.toml --pas 30000 --graines 10
cargo run -p genofauna-lab --release -- run --config config/comparaison.toml --pas 30000 --rejeu target/demo.gfrj
cargo run -p genofauna-lab --release -- rejeu-info target/demo.gfrj
cargo run -p genofauna-lab --release -- rejeu-verifier target/demo.gfrj

# L'évolution (étape 5a)
cargo run -p genofauna-lab --release -- evoluer --config config/evolution.toml --duree 36000 --repliques 8 --sortie target/evo1
cargo run -p genofauna-lab --release -- meilleur --dossier target/evo1/replique-1 --sortie target/evo1/replique-1/meilleur.json
cargo run -p genofauna-lab --release -- comparer --pas 30000 --graines 10 --genome target/evo1/replique-1/meilleur.json

# La prédation (étape 5b)
cargo run -p genofauna-lab --release -- evoluer --config config/predation.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/pred-amorce
cargo run -p genofauna-lab --release -- fuite --proie genomes/proies-5a.json --predateur genomes/predateur-amorce.json --graines 10 --duree 1800
cargo run -p genofauna-lab --release -- tournoi --dossier target/pred-amorce/replique-1

# Climat et refuges (étape 5c) : le même protocole amorcé, avec un gradient nord-sud
cargo run -p genofauna-lab --release -- evoluer --config config/climat.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/climat-amorce
# Le même dans le grand monde de 200 × 200 (choix X)
cargo run -p genofauna-lab --release -- evoluer --config config/climat-grand.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:380 --population-depart genomes/predateur-amorce.json:20 --sortie target/climat-grand
# Le même que climat.toml, avec 4 fourrés (refuges des petites proies)
cargo run -p genofauna-lab --release -- evoluer --config config/climat-refuges.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/climat-refuges

# Tests longs, ignorés par défaut (démo de l'étape 3, empreintes de
# référence, invariant de l'énergie et sanité de l'évolution)
cargo test --release -p genofauna-lab -- --ignored
```

### `genofauna-lab run`

Fait tourner un monde, affiche une ligne de statistiques à intervalle régulier puis, à la fin, le nombre de pas, le temps réel, la vitesse (pas par seconde) et l'empreinte finale de l'état du monde.

| Option | Rôle |
| --- | --- |
| `--config <fichier>` | Configuration du monde (défaut : `config/monde-defaut.toml`) |
| `--pas <N>` | Nombre de pas (défaut : 1000) |
| `--graine <N>` | Remplace la graine de la configuration |
| `--billes <N>` | Remplace le nombre de billes d'essai |
| `--creatures <N>` | Remplace le nombre de créatures |
| `--cerveau <type>` | Remplace le cerveau des créatures : `braitenberg`, `hasard` ou `immobile` |
| `--rapport <N>` | Une ligne de statistiques tous les N pas (défaut : 10 000) |
| `--csv <fichier>` | Écrit aussi les statistiques dans un fichier CSV |
| `--rejeu <fichier.gfrj>` | Enregistre aussi la simulation dans un fichier de rejeu (voir `docs/FORMAT-REJEU.md`) |
| `--rejeu-pas <k>` | Une image de rejeu tous les k pas (défaut : 1) |
| `--rejeu-debut <P>` | Commence le rejeu au pas P : une **fenêtre de rejeu** (défaut : 0, dès le démarrage) |

S'il y avait des créatures et qu'elles sont toutes mortes, la simulation s'arrête d'elle-même et le signale.

Exemples :

```
cargo run -p genofauna-lab --release -- run --pas 100000 --billes 500 --csv target/stats.csv
cargo run -p genofauna-lab --release -- run --config config/comparaison.toml --pas 30000 --rapport 1000 --cerveau hasard
```

### `genofauna-lab determinisme`

Fait tourner deux fois le même monde et compare leurs empreintes à chaque rapport. Affiche « Déterministe : oui » (code de sortie 0), ou « Déterministe : NON » avec le premier pas de divergence constaté (code 1). Accepte les mêmes options que `run`, sauf `--csv`.

### `genofauna-lab comparer`

Pour chaque graine de 1 à N, fait tourner le même monde avec chacun des trois cerveaux (`braitenberg`, `hasard`, `immobile`), puis affiche, par cerveau : la durée de vie moyenne (les créatures encore vivantes comptent avec leur âge actuel), les granules mangées par créature et les survivantes à la fin. Les simulations tournent en parallèle (une par fil) ; le résultat ne dépend pas du nombre de fils.

| Option | Rôle |
| --- | --- |
| `--config <fichier>` | Configuration du monde, avec une section `[creatures]` (défaut : `config/comparaison.toml`) |
| `--pas <N>` | Nombre de pas maximal de chaque simulation (défaut : 30 000) |
| `--duree <s>` | Durée maximale de chaque simulation en secondes simulées, à la place de `--pas` (par exemple 3 600) |
| `--graines <N>` | Graines 1 à N (défaut : 10) |
| `--genome <fichier.json>…` | Ajoute au tableau des clones de ces génomes (par exemple ceux écrits par `meilleur`) : lignes « génome 1 », « génome 2 »…, avec la liste des fichiers sous le tableau |

La dernière colonne donne la durée de vie rapportée à celle de `braitenberg`. Un génome est jugé avec `creatures.nombre` clones, sans reproduction ni mutation (la configuration doit avoir l'évolution inactive) ; comme Braitenberg, les clones ne paient pas les coûts du cerveau (`cout_neurone`, `cout_cable`), qui ne s'appliquent qu'avec l'évolution active.

Sous PowerShell, les jokers (`*`) ne sont pas développés pour un programme : pour comparer les génomes de toutes les répliques, écrire

```
cargo run -p genofauna-lab --release -- comparer --pas 30000 --graines 10 --genome (Resolve-Path -Relative target/evo1/replique-*/meilleur.json)
```

Depuis l'étape 5b, la comparaison de référence des génomes évolués se fait dans un monde où la nourriture est plus rare, sur une heure simulée (les génomes de l'étape 5a, en version 1, se lisent toujours) :

```
cargo run -p genofauna-lab --release -- comparer --config config/comparaison-dure.toml --duree 3600 --graines 10 --genome (Resolve-Path -Relative target/evo1/replique-*/meilleur.json)
```

### `genofauna-lab evoluer`

Fait évoluer N **répliques** du même monde (graines 1 à N), en parallèle (une par fil). Chaque réplique reste mono-fil et déterministe : elle donne les mêmes fichiers qu'on lance 1 ou 8 répliques. La configuration doit avoir l'évolution active (section `[evolution]`, `actif = true`).

| Option | Rôle |
| --- | --- |
| `--config <fichier>` | Configuration du monde (défaut : `config/evolution.toml`) |
| `--duree <s>` | Temps simulé de chaque réplique, en secondes (36 000 = 10 h) |
| `--repliques <N>` | Graines 1 à N (défaut : 1) |
| `--sortie <dossier>` | Dossier de sortie, un sous-dossier `replique-<graine>` par réplique. Un sous-dossier déjà rempli est refusé, pour ne pas mélanger deux évolutions |
| `--fenetres oui\|non` | Écrire les fenêtres de rejeu (défaut : `oui`) |
| `--population-depart <fichier.json:N>` | Répétable. La population de départ est faite de N clones de chaque génome, dans l'ordre, au lieu des fondateurs au génome de départ (protocole amorcé de l'étape 5b). Les omnivores et carnivores ne sont alors réensemencés par le plancher que pendant les 8 premières heures simulées (`evolution.plancher_predateurs_jusqu_a` = 28 800, si la configuration le laisse à 0). Pendant ces 8 heures, `config/predation.toml` garde aussi au moins 5 carnivores vivants (`evolution.carnivores_min`) |

Chaque réplique écrit, dans `<sortie>/replique-<graine>/` :
- `stats.csv` : une ligne au départ, puis toutes les 60 s simulées, et une à la fin. Colonnes :
  - temps, pas, population ;
  - naissances, morts et réensemencements, cumulés depuis le début ;
  - génération moyenne et maximale ; câbles actifs, neurones cachés, paires d'yeux et rayon moyens ;
  - sur la période écoulée depuis la ligne précédente : granules mangées (`granules_mangees_periode`), minutes vécues par l'ensemble des créatures (`minutes_vecues_periode`) et leur rapport, les granules mangées par minute de vie (`granules_par_minute_de_vie`) ;
  - l'énergie des granules, des créatures et du réservoir ;
  - les réensemencements par classe du génome (`reensemencements_herbivores`, `_omnivores`, `_carnivores`), cumulés depuis le début (étape 5b) ;
  - pour chaque classe (étape 5b) : population, rayon moyen et taille moyenne de mâchoire, 0 comptant pour une créature sans mâchoire (`population_herbivores`, `rayon_moyen_herbivores`, `machoire_moyenne_herbivores`, et de même pour `_omnivores` et `_carnivores`) ;
  - le régime moyen (`regime_moyen`) et le nombre de créatures par tranche de régime : `regime_0` de 0 à 0,1, … `regime_9` de 0,9 à 1 ;
  - cumulés depuis le début : `morsures`, `morts_famine`, `morts_tuees`, et `energie_predation`, l'énergie assimilée par les mordeurs. Sans prédation, ces colonnes restent à 0 ;
  - par bande (étape 5c ; `nord` = tiers du haut, `milieu`, `sud` = tiers du bas), pour les herbivores puis les carnivores : population, rayon moyen, nombre moyen de paires d'yeux et régime moyen (`nord_population_herbivores`, `nord_rayon_moyen_herbivores`, `nord_paires_yeux_herbivores`, `nord_regime_moyen_herbivores`, de même pour `_carnivores`, puis pour `milieu_` et `sud_`), puis le nombre de granules présentes dans chaque bande (`granules_nord`, `granules_milieu`, `granules_sud`). Toujours écrites, même sans gradient ;
  - dans les fourrés (étape 5c, refuges) : herbivores, carnivores et granules dont le centre est à l'intérieur d'un fourré (`herbivores_dans_fourres`, `carnivores_dans_fourres`, `granules_dans_fourres`). 0 sans fourré ;
  - croissance des petits (étape 5c) : herbivores et carnivores juvéniles vivants (`juveniles_herbivores`, `juveniles_carnivores`), et le cumul des créatures tuées alors qu'elles étaient juvéniles (`tuees_juveniles`). 0 sans croissance ;
- `archive-final.json` : l'archive à la fin, les génomes des créatures mortes qui ont laissé le plus de descendants ;
- `population-final.json` : les génomes des créatures vivantes à la fin ;
- `population-<heure>.json` : les génomes des créatures vivantes à la fin de chaque heure simulée (`population-1.json`, `population-2.json`…) ;
- `bilans-carnivores.csv` (étape 5c, diagnostic) : le bilan d'énergie de chaque carnivore, une ligne à sa mort (`fin` = `faim` ou `tuee`) puis une ligne par carnivore vivant à la fin (`vivante`) : âge, petits, proies tuées, proies à portée de vue, gains par source, dépenses par poste, énergie donnée aux petits, instants de la première et de la dernière proie, `juvenile` (1 si le carnivore grandissait encore : mort avant sa taille adulte), et pour un carnivore tué, son tueur (`tueur_classe`, `tueur_rayon`, `tueur_juvenile`) ;
- des **fenêtres de rejeu**, à ouvrir dans la visionneuse : `fenetre-<heure>.gfrj` (les 2 premières minutes de chaque heure simulée) et `fenetre-fin.gfrj` (les 5 dernières minutes), une image tous les 3 pas. Une fenêtre de 2 min avec une centaine de créatures pèse environ 3,5 Mo.

Une ligne de progression s'affiche à chaque heure simulée de chaque réplique (avec la prédation, la population par classe), puis un résumé dans l'ordre des graines. Si la population d'une réplique s'éteint (le réservoir ne permet plus de réensemencer), la réplique s'arrête et le résumé l'indique.

### `genofauna-lab meilleur`

Juge chaque génome distinct d'une réplique (population finale, puis archive) comme `comparer --genome` : des clones, sans reproduction ni mutation, sur les graines 1 à N. Écrit en JSON le génome dont la durée de vie moyenne est la plus longue (le premier lu en cas d'égalité) et affiche les cinq premiers.

| Option | Rôle |
| --- | --- |
| `--dossier <dossier>` | Dossier d'une réplique écrit par `evoluer` |
| `--config <fichier>` | Monde de jugement, avec l'évolution inactive (défaut : `config/comparaison.toml`, 20 clones) |
| `--graines <N>` | Graines 1 à N (défaut : 3) |
| `--pas <N>` | Nombre de pas maximal de chaque simulation (défaut : 30 000) |
| `--sortie <fichier.json>` | Fichier où écrire le meilleur génome |

Un génome est un fichier JSON versionné (champ `version`) : un génome d'une autre version, ou hors des bornes, est refusé avec un message clair.

### `genofauna-lab fuite`

Mesure la capacité d'une proie à échapper à un prédateur **figé** : 20 clones de la proie et 3 clones du prédateur, sans reproduction ni mutation, sur les graines 1 à N. Le monde est celui de la configuration, avec l'évolution inactive et la prédation **active** (réglages de sa section `[predation]`, ou ceux par défaut). Une fuite s'arrête à la durée donnée, ou quand toutes les proies sont mortes. Affiche la durée de vie moyenne des proies (les vivantes comptent avec leur âge à la fin), et la part des proies tuées par les prédateurs, mortes de faim et vivantes à la fin.

| Option | Rôle |
| --- | --- |
| `--config <fichier>` | Monde de la mesure (défaut : `config/fuite.toml`, le monde dur en 100 × 100) |
| `--proie <fichier.json>` | Génome de la proie |
| `--predateur <fichier.json>` | Génome du prédateur (défaut : `genomes/predateur-amorce.json`, le prédateur de référence) |
| `--graines <N>` | Graines 1 à N (défaut : 10) |
| `--duree <s>` | Durée maximale de chaque fuite, en secondes simulées (défaut : 1 800) |

### `genofauna-lab tournoi`

Course aux armements dans une réplique d'`evoluer` (protocole amorcé). Pour chaque époque (fin des heures 4, 8, 12, 16 et 20, lues dans `population-<heure>.json`) :
- la **meilleure proie** est l'herbivore qui vit le plus longtemps face au prédateur de référence ;
- le **meilleur prédateur** est le carnivore qui tue la plus grande part des proies de référence (`genomes/proies-5a.json`).

Seuls les génomes les plus fréquents de chaque classe sont jugés (`--candidats`, 10 par défaut), avec `fuite` sur 3 graines. Les génomes retenus sont écrits dans `<dossier>/tournoi/` (`proie-<heure>.json`, `predateur-<heure>.json`). Ensuite, chaque proie affronte chaque prédateur avec `fuite`. La proie de référence est en première ligne et le prédateur de référence en première colonne. Une matrice affiche, dans chaque case, la part des proies tuées.

Le tournoi affiche enfin la durée de vie de chaque proie face au prédateur de référence, comparée à celle de la proie de l'étape 5a : c'est le critère 2 de l'étape 5b. Avec `--heures 20`, le tournoi ne garde que la fin.

| Option | Rôle |
| --- | --- |
| `--dossier <dossier>` | Dossier d'une réplique écrit par `evoluer` |
| `--config <fichier>` | Monde des fuites (défaut : `config/fuite.toml`) |
| `--heures <liste>` | Époques, par exemple `4,8,12,16,20` (défaut) ; une heure sans fichier est ignorée |
| `--graines <N>` | Graines de chaque case de la matrice (défaut : 10) |
| `--duree <s>` | Durée maximale de chaque fuite (défaut : 1 800) |
| `--candidats <N>` | Génomes jugés par époque et par classe (défaut : 10) |
| `--graines-selection <N>` | Graines de chaque fuite de la sélection (défaut : 3) |
| `--proie-reference`, `--predateur-reference` | Génomes de référence (défauts : `genomes/proies-5a.json`, `genomes/predateur-amorce.json`) |

### Génomes de l'étape 5b

- `genomes/proies-5a.json` : le meilleur génome de la réplique 4 de l'étape 5a, converti au format en version 2 (sans mâchoire, régime 0, nouveaux canaux non câblés).
- `genomes/predateur-amorce.json` : le prédateur écrit à la main. Il a un rayon de 1,5 (plus gros que les proies évoluées, de rayon 1), une mâchoire de taille 0,6 et un régime de 0,7 (0,9 à l'origine, choix D du 2026-12-08 : encore carnivore, il profite un peu des granules). Son câblage est croisé, à la Braitenberg, sur le canal petite créature (poids 1, biais 0,3) : il fonce sur les créatures plus petites que lui.

### Courbes d'évolution

`python scripts/courbes-evolution.py target/evo1 docs/preuves-etape-5a` trace en SVG, à partir des `stats.csv` de chaque réplique, une courbe par réplique et par grandeur (moyenne de chaque heure simulée) : câbles actifs, neurones cachés, granules mangées par minute de vie, population, rayon ; avec la prédation, les classes et le régime (étape 5b) ; avec les bandes, la population des herbivores et des carnivores par bande et le rayon des herbivores au nord et au sud (étape 5c) ; avec des fourrés, les herbivores et les granules à l'intérieur ; avec la croissance des petits, les herbivores et les carnivores juvéniles et la part des créatures tuées qui étaient juvéniles. Il suffit de Python 3, sans bibliothèque à installer.

`python scripts/bilan-predateurs.py target/diagnostic` résume les `bilans-carnivores.csv` (étape 5c) : comment les carnivores finissent, ce qu'ils gagnent et dépensent, la part donnée aux petits, le délai avant la première proie, et, pour les morts de faim, le temps depuis la dernière proie et les proies à portée de vue ; pendant le plancher des prédateurs, après, et dans les 30 dernières minutes avant l'extinction. Avec la croissance des petits, il donne aussi la part des carnivores morts avant leur taille adulte, et qui tue les carnivores tués (jeunes et adultes à part, et la part tuée par sa propre lignée).

### Démo de l'étape 5a

```
genofauna-lab evoluer --config config/evolution.toml --duree 36000 --repliques 8 --sortie target/evo1
genofauna-lab meilleur --dossier target/evo1/replique-1 --sortie target/evo1/replique-1/meilleur.json   # et de même pour 2 à 8
genofauna-lab comparer --config config/comparaison.toml --pas 30000 --graines 10 --genome target/evo1/replique-*/meilleur.json
```

Sous PowerShell, remplacer le joker par `(Resolve-Path -Relative target/evo1/replique-*/meilleur.json)`. Résultats : `docs/PREUVES-ETAPE-5a.md`.

### Démo de l'étape 5b

```
genofauna-lab evoluer --config config/predation.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/pred-amorce
genofauna-lab evoluer --config config/predation.toml --duree 72000 --repliques 8 --sortie target/pred-spontane
genofauna-lab tournoi --dossier target/pred-amorce/replique-1 --heures 20    # critère 2, de même pour 2 à 8
genofauna-lab tournoi --dossier target/pred-amorce/replique-1                # matrice complète
python scripts/courbes-evolution.py target/pred-amorce docs/preuves-etape-5b/amorce
```

Environ 5 min de temps réel par protocole. Résultats : `docs/PREUVES-ETAPE-5b.md`.

### `genofauna-lab rejeu-info <fichier.gfrj>`

Décrit un fichier de rejeu, en lignes `clé : valeur` :
- l'en-tête (dont le pas de début et l'indicateur d'évolution) ;
- le nombre d'images, le dernier pas et la durée simulée ;
- les créatures nées et vivantes à la fin, les créatures déjà présentes au début d'une fenêtre ;
- le nombre d'événements de chaque type ;
- les reproductions, les réensemencements, la génération maximale, les neurones cachés et les câbles inactifs ;
- les contrôles, la taille du fichier ;
- l'avertissement éventuel, si le fichier est tronqué.

### `genofauna-lab rejeu-verifier <fichier.gfrj>`

Refait la simulation d'un rejeu (configuration et graine de l'en-tête) et compare les empreintes aux contrôles enregistrés, puis à l'empreinte finale. Pour une fenêtre de rejeu, la simulation refait d'abord tous les pas jusqu'au pas de début.

Affiche « Rejeu conforme : oui » (code de sortie 0), ou « Rejeu conforme : non » avec la première image divergente (code 1).

## Plugin Unity

```
powershell -ExecutionPolicy Bypass -File scripts/build-unity-plugin.ps1
```

Le script compile `genofauna-ffi` en mode release et copie `genofauna_ffi.dll` dans `unity/GenofaunaViewer/Assets/Plugins/`.

Unity verrouille la DLL dès qu'elle est chargée (premier Play) : pour recompiler le plugin, fermez Unity, lancez le script, puis rouvrez le projet.

Ouvrir `unity/GenofaunaViewer` dans Unity Hub, puis :

1. menu **Genofauna > Créer la scène Main** (une seule fois) ;
2. **Play** : l'écran affiche la version du cœur Rust et « 100 pas ».

Les déclarations C# des fonctions natives sont dans `Assets/Scripts/GenofaunaNative.cs` ; elles doivent rester alignées sur `crates/genofauna-ffi/include/genofauna.h`. Les murs des fourrés (étape 5c) sont calculés par le cœur, à partir de la configuration de l'en-tête du rejeu (`gf_obstacles_depuis_config`) : après une mise à jour, relancer `scripts/build-unity-plugin.ps1`, sinon la visionneuse ne les dessine pas.

## Visionneuse de rejeu (étape 4)

La visionneuse rejoue un fichier de rejeu écrit par l'atelier ; elle n'exécute aucune règle du monde (elle n'utilise pas le plugin natif).

```
cargo run -p genofauna-lab --release -- run --config config/comparaison.toml --pas 30000 --rejeu target/demo.gfrj
```

Dans Unity :
1. menu **Genofauna > Créer la scène Visionneuse** (une seule fois ; la scène est déjà dans le dépôt) ;
2. ouvrir `Assets/Scenes/Visionneuse.unity`, puis **Play** ;
3. dans le champ « Fichier », le chemin de `target/demo.gfrj` est proposé : **Ouvrir**. Le dernier fichier ouvert est rouvert automatiquement au Play suivant. Dans un exécutable, l'argument `-rejeu <chemin>` ouvre un fichier au démarrage.

| Commande | Effet |
| --- | --- |
| Espace | Lecture / pause |
| Flèches gauche et droite | Image précédente / suivante (met en pause) |
| ×0,25 … ×32 | Vitesse de lecture |
| Barre de temps, courbes | Cliquer ou glisser pour se déplacer dans le temps |
| Clic gauche | Sélectionner une créature (dans le vide : désélectionner) ; Échap : désélectionner |
| Molette | Zoom vers le point sous la souris |
| Bouton droit ou du milieu, glisser | Déplacer la vue |
| F | Recadrer sur tout le monde |
| « Suivre » | Garder la créature sélectionnée au centre |
| « Couleur » : Énergie / Lignée / Régime | Colorer les créatures selon leur réserve, selon leur lignée (une teinte par fondateur), ou selon leur classe (vert herbivore, jaune omnivore, rouge carnivore) |
| + et - | Agrandir ou réduire l'interface (réglage mémorisé) |

Créature sélectionnée : génération, parent, fondateur (avec la couleur de sa lignée) et descendants directs ; âge, granules mangées, réserve, énergie du corps ; entrées (yeux, numérotés par paire quand il y en a plusieurs) et sorties (déplaceurs) du cerveau ; schéma du cerveau, avec les neurones cachés en colonnes selon leur profondeur (plus long chemin depuis les entrées) et les câbles inactifs en pointillé. La valeur d'un neurone caché n'est pas dans le rejeu : la visionneuse la recalcule à partir des entrées enregistrées, pour l'affichage seulement. Dans le monde : ses cônes de vision (plus lumineux quand l'œil voit de la nourriture) et sa trace des 10 dernières secondes.

Avec la prédation (étape 5b) : la créature sélectionnée montre aussi sa classe, son régime, sa mâchoire, ses proies tuées et, morte, qui l'a tuée ; ses entrées sont rangées par œil, une barre par canal (nourriture, petite créature, danger). La vue d'ensemble donne les morsures, les morts tuées et la population par classe, avec sa courbe.

Couleurs : granules vertes, granules de carcasse brunes, billes grises, créatures du rouge (réserve vide) au bleu (réserve pleine), couleur de leur lignée ou de leur classe, flammes orange des déplaceurs proportionnelles à leur commande. Une mâchoire se voit comme deux crocs clairs à l'avant ; chaque morsure fait un bref éclair jaune devant le mordeur.

### Tests de la visionneuse

Unity fermé :

```
"C:\Program Files\Unity\Hub\Editor\6000.3.30f1\Editor\Unity.exe" -batchmode -projectPath unity/GenofaunaViewer -runTests -testPlatform EditMode -testResults target/unity-tests.xml
```

Les tests relisent `Assets/Tests/Donnees/petit.gfrj` (une fenêtre de rejeu d'un monde qui évolue, `config/rejeu-test.toml`) et le comparent à `petit.info.txt` (sortie de `rejeu-info`). Ils relisent aussi `corps-varies.gfrj` (corps modifiés à la main). Après un changement du format ou des règles du monde, régénérer ces fichiers :

```
powershell -ExecutionPolicy Bypass -File scripts/generer-rejeu-test.ps1
```
