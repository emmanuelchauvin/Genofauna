# Genofauna — Preuves de l'étape 5b (La mâchoire), premier passage

Ce rapport se réfère à `docs/Etape-5b.md` (§8 « Démo et critères », §10 « Définition de terminé »). Il rend compte d'un **premier passage** : le code est complet et vérifié, mais les critères de la démo **ne sont pas atteints**. Comme le demande le §8.2, aucune règle n'a été changée pour forcer le résultat. Les hypothèses et les choix possibles sont au §4 ; la décision revient au porteur du projet.

- **Date** : 8 décembre 2026, sur le PC de développement (Windows 11, 22 fils).
- **Dépôt** : branche `main`, commits du §5.

## 1. Synthèse

| # | Critère (Etape-5b.md §10) | Statut | Preuve |
| --- | --- | --- | --- |
| 1 | Préalables dans un commit séparé : mesure non saturée, plancher par classe | ✅ | `f6d1097` |
| 2 | `fmt`, `clippy`, tests en local et en CI ; tests Unity verts | ✅ | §2.1 |
| 3 | Empreintes des étapes précédentes inchangées sans prédation | ✅ | §2.2 |
| 4 | Invariant du cycle fermé exact avec la prédation | ✅ | §2.2 |
| 5 | Protocole amorcé : résultat rapporté | ✅ rapporté, **critères NON atteints** | §3.1 |
| 6 | Protocole spontané : résultat rapporté, réplique par réplique | ✅ rapporté, **la prédation n'émerge pas** | §3.2 |
| 7 | Visionneuse : mâchoires, couleur par régime, morsures, classes | ✅ vérifiée à l'écran par le porteur du projet | §2.3 |
| 8 | Documents mis à jour | ✅ | §5 |
| 9 | Rapport avec courbes par classe, répartition du régime, matrices de `tournoi`, captures | ⏳ courbes et matrices ici ; captures d'un prédateur et d'une proie en fuite à faire après la décision du §4 | §3 |

## 2. Vérifications

### 2.1 Qualité du code

```
cargo fmt --all --check                                   → aucun écart
cargo clippy --workspace --all-targets -- -D warnings     → aucun avertissement
cargo test --workspace
  genofauna-core : 149 réussis, 0 échec, 1 ignoré
  genofauna-ffi  :   4 réussis
  genofauna-lab  :  45 réussis, 0 échec, 6 ignorés (tests longs)
```

Tests Unity en mode édition (Unity fermé) : **18 sur 18**. CI verte sur chaque commit poussé.

### 2.2 Compatibilité et cycle fermé

`cargo test -p genofauna-lab --release -- --ignored empreintes_de_reference invariant_de_l_energie_tient_avec` : 3 réussis.

- Empreintes de référence inchangées : `2043db9c87ec6b3b`, `b06978942a04dfcf`, `b91321a70187c2d4` (étape 3), `84359cb714fda8e8` (évolution de l'étape 5a, 20 000 pas).
- Invariant exact à chaque pas sur 100 000 pas de `config/predation.toml` avec la population amorcée : morsures, morts tuées, carcasses et naissances comprises.
- `evoluer` avec la prédation et une population de départ donne les mêmes fichiers avec 1 ou 8 répliques (test `evoluer_avec_une_population_de_depart_…`).

### 2.3 Visionneuse

Vérifiée à l'écran par le porteur du projet sur `petit.gfrj` (prédation active) : couleur par régime, crocs cernés, éclairs de morsure, classe et proies tuées dans le panneau, entrées par œil et par canal, schéma du cerveau à 18 entrées (entrées sans câble masquées).

## 3. Démo

```
genofauna-lab evoluer --config config/predation.toml --duree 72000 --repliques 8 \
    --population-depart genomes/proies-5a.json:90 --population-depart genomes/predateur-amorce.json:10 \
    --sortie target/pred-amorce                                                  # 248 s de temps réel
genofauna-lab evoluer --config config/predation.toml --duree 72000 --repliques 8 --sortie target/pred-spontane   # 304 s
genofauna-lab tournoi --dossier target/pred-amorce/replique-<n> --heures 20      # n = 1 à 8 (critère 2)
genofauna-lab tournoi --dossier target/pred-amorce/replique-1                    # et replique-3
python scripts/courbes-evolution.py target/pred-amorce docs/preuves-etape-5b/amorce
python scripts/courbes-evolution.py target/pred-spontane docs/preuves-etape-5b/spontane
```

### 3.1 Protocole amorcé (critère du jalon 1)

| Réplique | Carnivores : dernier relevé non nul | Population finale (H/O/C) | Morsures | Morts tuées | Morts de faim | Proie 20 h ÷ proie 5a (`fuite`) |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 120 s | 45 / 0 / 0 | 10 705 | 49 | 8 057 | **1,65** |
| 2 | 60 s | 37 / 0 / 0 | 3 112 | 21 | 8 074 | 1,49 |
| 3 | 60 s | 38 / 0 / 0 | 8 991 | 60 | 8 386 | 1,37 |
| 4 | 60 s | 40 / 0 / 0 | 5 767 | 26 | 7 924 | **1,87** |
| 5 | 120 s | 27 / 0 / 0 | 10 106 | 54 | 8 882 | 1,26 |
| 6 | 120 s | 43 / 0 / 0 | 5 114 | 36 | 7 812 | 1,48 |
| 7 | 120 s | 37 / 0 / 0 | 5 217 | 43 | 8 082 | 1,35 |
| 8 | 120 s | 38 / 0 / 0 | 5 529 | 34 | 8 019 | 1,45 |

- **Critère 1, coexistence : 0 réplique sur 8.** Les 10 prédateurs disparaissent dans les 2 premières minutes de toutes les répliques ; aucun omnivore ni carnivore ne réapparaît ensuite. Aucun réensemencement n'a eu lieu : la population n'est jamais descendue sous le plancher (20 ; minimum observé 25 à 28), donc la règle « prédateurs réensemencés pendant la première heure » n'a jamais joué.
- **Critère 2, fuite : 2 répliques sur 8** atteignent 1,5 (1, 4) ; deux en sont tout près (2 : 1,49 ; 6 : 1,48). Mais ce gain ne mesure pas une fuite : face au prédateur de référence, seules 2 à 6 % des proies sont tuées, quelle que soit l'époque ; elles meurent surtout de faim, et la proie de la fin vit plus longtemps parce qu'elle se nourrit mieux.
- Les morsures cumulées (3 000 à 10 700) viennent presque toutes, après les 2 premières minutes, d'**herbivores portant une mâchoire** (régime < 0,3), apparus par mutation.

Matrices de `tournoi` (part des proies tuées ; une seule colonne, faute de carnivore à chaque époque) :

| Proie | Réplique 1 | Réplique 3 |
| --- | --- | --- |
| proie 5a | 2 % | 2 % |
| proie 4 h | 2 % | 0 % |
| proie 8 h | 3 % | 4 % |
| proie 12 h | 4 % | 2 % |
| proie 16 h | 6 % | 3 % |
| proie 20 h | 4 % | 6 % |

Durée de vie face au prédateur de référence, rapportée à la proie 5a (538,8 s) : réplique 1 : 1,33 / 1,52 / 1,34 / 1,43 / 1,65 ; réplique 3 : 1,01 / 1,50 / 1,35 / 1,31 / 1,37 (heures 4 à 20).

**Pourquoi les prédateurs meurent** (sonde sur les 150 premières secondes, graines 1 à 4) :

| Graine | Morsures prédateur → proie (énergie prise) | Prédateur → prédateur (énergie prise) | Proies tuées | Prédateurs tués par un prédateur | Âge à la mort des prédateurs |
| --- | --- | --- | --- | --- | --- |
| 1 | 487 (388) | 102 (81) | 4 | 1 | 27 à 148 s, 9 de faim |
| 2 | 315 (252) | 201 (160) | 3 | 2 | 25 à 87 s, 8 de faim |
| 3 | 274 (218) | 133 (106) | 2 | 2 | 15 à 90 s, 8 de faim |
| 4 | 195 (155) | 96 (76) | 1 | 2 | 8 à 104 s, 7 de faim |

### 3.2 Protocole spontané (exploratoire)

| Réplique | Omnivores ou carnivores apparus | Régime moyen maximal | Taille moyenne de mâchoire des herbivores, maximum | Morsures | Morts tuées | Réensemencements |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | aucun | 0,082 | 0,10 | 7 075 | 43 | 153 |
| 2 | aucun | 0,039 | 0,06 | 10 295 | 48 | 173 |
| 3 | aucun | 0,034 | 0,21 | 10 346 | 83 | 140 |
| 4 | aucun | 0,056 | 0,07 | 10 537 | 72 | 124 |
| 5 | aucun | 0,043 | 0,08 | 4 441 | 30 | 123 |
| 6 | aucun | 0,028 | 0,06 | 2 766 | 15 | 129 |
| 7 | aucun | 0,047 | 0,07 | 12 615 | 58 | 160 |
| 8 | aucun | 0,029 | 0,30 | 112 284 | 278 | 133 |

- **La prédation n'émerge dans aucune réplique.** Aucune créature n'a eu un régime ≥ 0,3 à un relevé (toutes les 60 s). Des mâchoires apparaissent par mutation et disparaissent ; les herbivores qui en portent mordent et tuent parfois (réplique 8 : 278 morts tuées), mais n'en tirent presque rien (`energie_predation` de 5 à 234 en 20 h).
- **Canal danger** : à la fin, toutes les créatures ont au moins un câble actif partant de chaque canal (nourriture, petite créature, danger) ; avec 8 à 39 câbles actifs en moyenne pour 6 entrées, cela ne prouve pas qu'elles réagissent au danger.
- **Taille des proies** : le rayon moyen des herbivores reste au minimum (1,00 à 1,01) dans les deux protocoles ; être gros ne protège pas, faute de prédateurs.

### 3.3 Courbes

Dans `docs/preuves-etape-5b/amorce/` et `docs/preuves-etape-5b/spontane/` : population par classe (`population-herbivores.svg`, `-omnivores.svg`, `-carnivores.svg`), régime moyen (`regime-moyen.svg`), répartition du régime au fil des heures (`regime-repartition.svg`), rayon des herbivores (`rayon-herbivores.svg`), et les courbes de l'étape 5a (câbles, neurones, granules par minute, population, rayon).

## 4. Hypothèses et choix soumis au porteur du projet

Aucune de ces pistes n'a été appliquée.

1. **Les prédateurs meurent de faim avant d'avoir chassé.** Ils partent avec 50 d'énergie et dépensent environ 1 par seconde (corps 0,5, déplaceurs jusqu'à 1, yeux 0,14, mâchoire 0,18) : environ 45 s d'autonomie. Avec un régime de 0,9, une granule ne leur rapporte que 10 % de son énergie.
2. **Une proie contient peu d'énergie.** Son corps (rayon 1) vaut 20 × (1/1,5)² ≈ 8,9, dont 63 % assimilables : 5,6. Une proie affamée a aussi peu de réserve. Une morsure prend 0,8 par pas, et les collisions écartent vite la proie de la mâchoire.
3. **Les prédateurs se mangent entre eux.** Avec `rapport_taille_max = 1`, une créature de même taille est une « petite créature » et peut être mordue : 25 à 40 % des morsures des prédateurs touchent un autre prédateur, et 1 à 2 prédateurs sur 10 sont tués ainsi.
4. **Le filet de la première heure n'a jamais servi** : le plancher ne réensemence que sous 20 créatures, et la population amorcée n'y est jamais descendue.
5. **Spontané : le régime est contre-sélectionné.** Tant qu'il n'y a pas de proie facile, chaque dixième de régime fait perdre 10 % de chaque granule ; une mutation de régime est rare (probabilité 0,1, écart-type 0,05) et la dérive vers 0,3 n'a pas lieu.
6. **La mesure `fuite` mesure surtout la faim** : dans `comparaison-dure.toml` (200 × 200, 23 créatures), proies et prédateurs se croisent rarement.

Choix possibles, à décider (chacun change une règle, un réglage ou le protocole) :

- **A.** `rapport_taille_max` à 0,8 : on ne mord ni ne voit comme proie une créature de même taille (règle).
- **B.** Un filet de prédateurs pendant la première heure qui ne dépend pas du plancher général, par exemple garder au moins 5 carnivores (protocole).
- **C.** Prédation plus rentable : `rendement_predation` 0,9, ou `force_morsure` plus forte (réglages).
- **D.** Prédateur amorcé moins exigeant : régime 0,7, encore carnivore, pour profiter un peu des granules (génome écrit à la main ; le §5.3 fixe 0,9).
- **E.** `fuite` dans un monde plus petit, où proies et prédateurs se rencontrent (mesure).

## 5. Commits et documents

| Commit | Contenu |
| --- | --- |
| `f6d1097` | Préalables : `comparer --duree`, `comparaison-dure.toml`, plancher par classe |
| `e28ef97` | Mâchoire, régime, `[predation]`, canaux petite créature et danger |
| `fa5259a`, `efe64ce` | Digestion selon le régime, morsures, morts tuées |
| `49da4d9`, `5e8fb51`, `9ac10ea` | Rejeu version 3, visionneuse |
| `feb77da` | Atelier : `--population-depart`, `fuite`, `tournoi`, colonnes de `stats.csv` |
| ce commit | Démo, courbes, rapport, SPEC, GLOSSAIRE, DECISIONS, README |

Documents mis à jour : `docs/SPEC.md` (section « Étape 5b »), `docs/GLOSSAIRE.md` (10 termes), `docs/FORMAT-REJEU.md` (version 3), `docs/DECISIONS.md`, `README.md`, `scripts/courbes-evolution.py` (courbes par classe et répartition du régime).
