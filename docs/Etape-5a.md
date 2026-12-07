# Genofauna — Étape 5a : L'évolution

Document destiné à l'outil de codage. Version : 7 décembre 2026.
Prérequis : étape 4 terminée.

## 1. Objectif

Faire évoluer les créatures. Chaque créature porte un **génome** qui décrit son corps et son cerveau. Quand elle a accumulé assez d'énergie, elle se reproduit seule et transmet à son petit une copie mutée de son génome. Aucun score n'est calculé : est sélectionné ce qui survit et se reproduit dans le monde.

Une seule espèce à cette étape. Le prédateur arrive à l'étape 5b.

**Démo de fin** : on part de créatures sans aucun câble entre leurs yeux et leurs déplaceurs. Après quelques heures de temps simulé, l'évolution a retrouvé seule un comportement de recherche de nourriture. Placées dans le monde de comparaison de l'étape 3, les meilleures créatures évoluées vivent au moins aussi longtemps que les créatures Braitenberg câblées à la main.

## 2. Préalables

Aucun préalable de code. Créer seulement `config/evolution.toml` (§6.1) et vérifier que la visionneuse affiche correctement une créature dont le corps diffère du corps fixe de l'étape 3 (au besoin, avec un rejeu de test fabriqué à la main).

## 3. Le génome

### 3.1 Principes

- Le génome est une **donnée** : une structure sérialisable (serde), versionnée, sans logique de simulation.
- Il se traduit en un `PlanCorps` et un `Cerveau`, les structures déjà utilisées à l'étape 3. La créature Braitenberg de l'étape 3 doit pouvoir s'écrire comme un génome.
- **Symétrie bilatérale imposée** : le génome décrit des **paires** d'organes ; chaque paire produit un organe gauche et un organe droit symétriques.

### 3.2 Gènes du corps

| Gène | Bornes | Rôle |
| --- | --- | --- |
| `rayon` | 1,0 à 2,5 | Taille du corps |
| `paires_yeux` | 1 à 3 paires | Pour chaque paire : `angle` (0 à 1,5 rad), `demi_angle` (0,2 à 1,2 rad), `portee` (5 à 25 u) |
| `paires_deplaceurs` | 1 paire à cette étape | Pour la paire : `force` (0,5 à 1,5, facteur de `force_deplaceur`) |

La bouche reste unique, à l'avant.

### 3.3 Le prix du corps

Sans coût, l'évolution maximiserait tout. Chaque avantage se paie :

- **Masse** : `masse = masse_ref × (rayon / rayon_ref)²`. Un gros corps pousse moins vite pour la même force.
- **Énergie du corps** : `energie_corps × (rayon / rayon_ref)²`. Un gros corps coûte plus cher à fabriquer, et laisse une plus grosse carcasse.
- **Métabolisme** : `cout_base × (rayon / rayon_ref)²`.
- **Œil** : `cout_oeil × (portee / 15) × (demi_angle / 0,8)`, par œil. Voir loin et large coûte.
- **Déplaceur** : `cout_deplaceur × force × commande`, comme à l'étape 3 pondéré par la force.
- **Cerveau** : `cout_neurone` par neurone caché et `cout_cable` par câble, par seconde. Petits, mais non nuls, pour limiter l'enflure.

`rayon_ref` et `masse_ref` sont les valeurs de l'étape 3 (1,5 et 1,0) : la créature de l'étape 3 garde exactement ses coûts.

### 3.4 Gènes du cerveau

Structure inspirée de NEAT, écrite maison :

- **Neurones d'entrée** : un par œil et par canal de perception (canal `nourriture` seul à cette étape). Leur nombre suit le corps.
- **Neurones de sortie** : un par déplaceur. Chacun a un biais.
- **Neurones cachés** : identifiants stables, un biais chacun, activation `tanh`.
- **Câbles** : `(source, cible, poids, actif)`. Seuls les câbles allant vers l'avant sont permis à cette étape (le cerveau est un graphe sans cycle). Les sorties restent bornées dans `[0, 1]` comme à l'étape 3.
- Les entrées et sorties sont rattachées à leur organe par un identifiant d'organe stable : si une paire d'yeux disparaît, ses neurones d'entrée et les câbles qui en partent disparaissent avec elle.

Évaluation : ordre topologique calculé une fois à la naissance, puis une passe par pas.

### 3.5 Génome de départ

Corps : rayon 1,5, une paire d'yeux et une paire de déplaceurs aux valeurs de l'étape 3. Cerveau : **aucun câble**, aucun neurone caché, biais des sorties tirés au hasard dans `[0, 0,5]`. Une telle créature avance ou tourne en rond sans rien voir : tout reste à inventer.

## 4. Mutations

À chaque naissance, le génome du petit est une copie de celui du parent, puis chaque mutation est tentée avec sa probabilité (configurable, section `[evolution]`) :

| Mutation | Probabilité par défaut | Détail |
| --- | --- | --- |
| Perturber un poids | 0,1 par câble | Ajout d'un bruit gaussien d'écart-type 0,3 |
| Remplacer un poids | 0,01 par câble | Nouveau poids uniforme dans `[-2, 2]` |
| Perturber un biais | 0,1 par neurone | Bruit gaussien d'écart-type 0,2 |
| Ajouter un câble | 0,15 par génome | Entre deux neurones non reliés, sans créer de cycle ; poids uniforme `[-1, 1]` |
| Désactiver un câble | 0,03 par génome | Un câble actif au hasard devient inactif |
| Insérer un neurone | 0,03 par génome | Un câble actif `a → b` de poids `w` est désactivé ; on crée `a → n` (poids 1) et `n → b` (poids `w`) |
| Perturber un gène du corps | 0,1 par gène | Bruit gaussien de 5 % de l'étendue de ses bornes, puis borné |
| Ajouter une paire d'yeux | 0,02 par génome | Si moins de 3 paires ; paramètres tirés dans les bornes, sans câble |
| Retirer une paire d'yeux | 0,02 par génome | Si plus d'une paire ; ses neurones et câbles disparaissent |

Tous les tirages passent par le générateur du **petit**, `rng::deriver(graine, identifiant_du_petit)`. Le petit hérite donc d'un génome déterministe.

## 5. Reproduction et population

### 5.1 Naissance

Une créature se reproduit quand :

- son énergie disponible atteint `seuil_reproduction` (défaut 100) ;
- son âge dépasse `age_min_reproduction` (défaut 5 s) ;
- la population est sous `population_max` (défaut 400).

**Le parent paie tout**, dans le cycle fermé :

- l'énergie initiale du petit et l'énergie de son corps passent du parent au petit ;
- un coût de reproduction (`cout_reproduction`, défaut 10) passe du parent au réservoir.

Le petit apparaît juste derrière le parent, avec la même orientation. Il reçoit un identifiant neuf ; on note l'identifiant de son parent et sa **génération** (celle du parent + 1).

Le réservoir n'est pas sollicité : une naissance déplace de l'énergie, elle n'en crée pas.

### 5.2 Population de départ et plancher

- Au démarrage, `population_initiale` créatures (défaut 100) naissent avec le génome de départ (§3.5), leur énergie prise dans le réservoir comme à l'étape 3.
- **Plancher** : si la population tombe sous `population_min` (défaut 20), on crée de nouvelles créatures jusqu'à revenir au plancher, en prenant l'énergie dans le réservoir (si possible). Leur génome est tiré dans l'**archive** (§5.3) s'il y en a une, sinon c'est le génome de départ. Chaque réensemencement est un événement, compté dans les statistiques. C'est une béquille : le rapport de preuves doit dire combien de fois elle a servi.

### 5.3 Archive et lignées

- L'archive garde les génomes des 50 créatures mortes ayant laissé le plus de descendants directs (mise à jour à chaque mort, ordre déterministe en cas d'égalité : identifiant le plus petit).
- Chaque créature porte l'identifiant de son **fondateur** (l'ancêtre né au démarrage ou par réensemencement). Il sert à colorer les lignées dans la visionneuse.

## 6. Configuration et atelier

### 6.1 Configuration

Nouvelle section `[evolution]` (structure `ConfigEvolution`) : `actif` (booléen, défaut `false`, pour que les mondes des étapes 2 à 4 restent inchangés), seuils et coûts de reproduction, population initiale, minimale et maximale, toutes les probabilités de mutation, `cout_neurone`, `cout_cable`.

Nouveau fichier `config/evolution.toml`, point de départ à ajuster si besoin (noter les ajustements et leur raison dans `DECISIONS.md`) :

- monde 200 × 200, `energie_totale_max = 20000`, `debit_nourriture = 5`, `granules_initiales = 500` ;
- `[creatures]` : valeurs de l'étape 3 ;
- `[evolution]` : `actif = true`, valeurs par défaut ci-dessus.

### 6.2 Commande `evoluer`

```
genofauna-lab evoluer --config config/evolution.toml --duree 36000 --repliques 8 --sortie target/evo1
```

- `--duree` : temps simulé en secondes (36 000 s = 10 h).
- `--repliques N` : N simulations indépendantes, graines 1 à N, en parallèle (une par fil).
- Pour chaque réplique, un dossier `replique-<graine>/` contenant :
  - `stats.csv` : toutes les 60 s simulées, population, naissances et morts cumulées, réensemencements, génération moyenne et maximale, nombre moyen de câbles actifs et de neurones cachés, nombre moyen de paires d'yeux, rayon moyen, **granules mangées par créature et par minute de vie** (sur la dernière fenêtre), énergie des trois compartiments ;
  - `archive-final.json` : l'archive en fin de simulation ;
  - `population-final.json` : les génomes de toutes les créatures vivantes à la fin ;
  - des **rejeux par fenêtres** : `fenetre-<heure>.gfrj`, 2 minutes simulées au début de chaque heure simulée, plus `fenetre-fin.gfrj` sur les 5 dernières minutes. Chaque fenêtre est un rejeu complet et autonome : son en-tête permet de la régénérer (graine, configuration, pas de début). Option `--fenetres non` pour s'en passer.
- À la fin, un résumé en console : pour chaque réplique, population finale, génération maximale, réensemencements, câbles et neurones moyens.

### 6.3 Commande `meilleur`

```
genofauna-lab meilleur --dossier target/evo1/replique-1 --config config/comparaison.toml --graines 3 --sortie target/evo1/replique-1/meilleur.json
```

Évalue chaque génome distinct de `population-final.json` et de `archive-final.json` dans le monde de comparaison de l'étape 3 : 20 clones du génome, **sans reproduction ni mutation**, sur 3 graines. Garde celui dont la durée de vie moyenne est la plus longue et l'écrit dans un fichier `genome.json` (format versionné).

### 6.4 Commande `comparer` étendue

`comparer` accepte un ou plusieurs `--genome fichier.json` en plus des trois cerveaux de l'étape 3, et les ajoute au tableau. C'est cette commande qui juge la démo.

### 6.5 Performances et parallélisme

- Une simulation reste mono-fil et déterministe ; le parallélisme est entre répliques.
- Mesurer, en release, la vitesse d'`evoluer` sur une réplique et sur 8 en parallèle, et la durée réelle d'une évolution de 10 h simulées. Noter dans `DECISIONS.md`.

## 7. Rejeu et visionneuse

- Le format de rejeu décrit déjà un corps et un cerveau par créature. Vérifier qu'il couvre les neurones cachés et les câbles inactifs ; sinon, faire évoluer le format (version 2) et la visionneuse en même temps.
- Ajouter à l'événement de naissance : identifiant du parent, génération, fondateur.
- **Visionneuse** :
  - dessiner des corps variables (taille, nombre et ouverture des yeux) ;
  - schéma du cerveau avec neurones cachés, disposés en colonnes selon leur profondeur ; câbles inactifs en pointillé ou masqués ;
  - option de couleur par **lignée** (teinte tirée de l'identifiant du fondateur), en plus de la couleur par énergie ;
  - dans le panneau d'inspection : génération, parent, fondateur, nombre de descendants directs.

## 8. Tests

- **Génome ↔ créature** : le génome Braitenberg produit exactement le corps et le cerveau de l'étape 3 ; une simulation de l'étape 3 avec des créatures issues de ce génome donne la même empreinte qu'avant (évolution désactivée).
- **Sérialisation** : aller-retour JSON d'un génome ; une version inconnue est refusée.
- **Mutations** : chaque mutation garde le génome valide (bornes respectées, cerveau sans cycle, entrées et sorties cohérentes avec le corps) ; test sur 10 000 mutations successives aléatoires.
- **Insérer un neurone** : le comportement du cerveau change peu juste après l'insertion (même signe de sortie pour une même entrée, dans la plupart des cas).
- **Retirer une paire d'yeux** : ses neurones et câbles disparaissent, le cerveau reste évaluable.
- **Coûts** : la créature de l'étape 3 a exactement ses coûts d'avant ; un œil deux fois plus portant coûte deux fois plus.
- **Reproduction** : le parent perd exactement `energie_initiale + energie_corps du petit + cout_reproduction` ; le réservoir gagne exactement `cout_reproduction` ; l'invariant du cycle fermé tient à chaque pas sur 100 000 pas d'évolution, naissances, morts et réensemencements compris.
- **Plancher** : quand la population passe sous le plancher, elle y revient au pas suivant si le réservoir le permet, et l'événement est compté.
- **Déterminisme** : `evoluer` donne les mêmes fichiers (stats, archive, population) avec la même graine, qu'on lance 1 ou 8 répliques en parallèle.
- **Sanité de l'évolution** (test long, `#[ignore]`) : sur 3 répliques de 2 h simulées, le nombre moyen de câbles actifs est supérieur à 0 et les granules mangées par minute de vie augmentent entre la première et la dernière heure.

## 9. Démo et critère de réussite

1. `evoluer --config config/evolution.toml --duree 36000 --repliques 8 --sortie target/evo1`.
2. `meilleur` sur chacune des 8 répliques.
3. `comparer --config config/comparaison.toml --pas 30000 --graines 10 --genome target/evo1/replique-*/meilleur.json`.

**Critère** : sur au moins 6 répliques sur 8, le meilleur génome évolué atteint une durée de vie moyenne **au moins égale à 90 % de celle de Braitenberg**, et nettement supérieure à `hasard`.

Si le critère n'est pas atteint, **ne pas modifier les règles au hasard**. Rassembler d'abord les courbes (`stats.csv`), regarder les fenêtres de rejeu dans la visionneuse, formuler une hypothèse, et la soumettre au porteur du projet avant tout changement. Pistes probables : pression de sélection trop faible (monde trop riche), mutations trop fortes ou trop faibles, coûts du cerveau mal dosés.

Le rapport doit aussi décrire, captures à l'appui, **à quoi ressemblent les créatures évoluées** : corps, câblage, comportement observé dans la visionneuse. L'évolution a-t-elle retrouvé le câblage croisé de Braitenberg, ou inventé autre chose ?

## 10. Documents à mettre à jour

- `docs/SPEC.md` : section « Étape 5a » (génome, coûts, mutations, reproduction, plancher, archive).
- `docs/GLOSSAIRE.md` : **Génome**, **Mutation** (préciser), **Génération**, **Parent**, **Fondateur**, **Lignée**, **Archive**, **Réensemencement**, **Réplique**, **Fenêtre de rejeu**, **Neurone caché**.
- `docs/FORMAT-REJEU.md` : si le format évolue.
- `docs/DECISIONS.md` : ajustements de `evolution.toml`, performances, résultats de la démo.
- `README.md` : commandes `evoluer` et `meilleur`, option `--genome` de `comparer`.

## 11. Définition de « terminé »

- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI ; tests Unity en mode édition verts.
- [ ] L'invariant du cycle fermé tient exactement avec naissances et réensemencements.
- [ ] `evoluer` est déterministe, quel que soit le nombre de répliques en parallèle.
- [ ] La démo du §9 est faite ; son résultat est rapporté, **critère atteint ou non**.
- [ ] La visionneuse affiche des créatures évoluées (corps variables, cerveaux avec neurones cachés, couleur par lignée).
- [ ] Performances notées dans `DECISIONS.md`.
- [ ] Documents mis à jour.
- [ ] Rapport `PREUVES-ETAPE-5a.md`, avec courbes d'évolution (câbles, neurones, granules par minute de vie au fil des heures), tableau de `comparer`, et captures de créatures évoluées.

## 12. Hors périmètre

- Prédateur, plusieurs espèces, canaux `proie` et `predateur` (étape 5b).
- Reproduction sexuée et croisement (étape 8).
- Câbles récurrents, états internes, apprentissage pendant la vie (étape 6).
- Branchement temps réel d'Unity (étape 7).
