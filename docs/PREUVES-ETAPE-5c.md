# Genofauna — Preuves de l'étape 5c (Climat et refuges) — Jalon 1 validé

Ce rapport se réfère à `docs/Etape-5c.md` (§6 « Démo et critères », §9 « Définition de terminé »). Le monde est celui du neuvième passage de l'étape 5b (`config/predation.toml`), avec un **gradient nord-sud de la nourriture** de 0,8 (`config/climat.toml`) : neuf fois plus de nourriture au sud qu'au nord, la même quantité au total. Aucune autre règle n'a changé. La comparaison porte sur le neuvième passage de la 5b (`docs/PREUVES-ETAPE-5b.md` §3.11).

- **Date** : 9 décembre 2026, sur le PC de développement (Windows 11, 22 fils).
- **Dépôt** : branche `main`, commits du §5.

## 1. Synthèse

| # | Critère (Etape-5c.md §9) | Statut | Preuve |
| --- | --- | --- | --- |
| 1 | `fmt`, `clippy`, tests en local et en CI | ✅ | §2 |
| 2 | Empreintes des étapes précédentes inchangées à gradient nul | ✅ | §2 |
| 3 | Répartition des granules conforme à la théorie (test) | ✅ | §2 |
| 4 | Invariant du cycle fermé exact avec gradient | ✅ | §2 |
| 5 | Protocole amorcé : résultat rapporté, comparé au neuvième passage de la 5b | ✅ rapporté : coexistence **NON atteinte** (0/8), mais prédateurs seuls 3 fois plus longtemps (médiane 40 min contre 14 min) | §3.1 |
| 5 bis | Choix X (gradient dans le grand monde) : résultat rapporté | ✅ rapporté : coexistence **NON atteinte** (0/8) ; survie médiane 1 h 40, très dispersée (5 min à 5 h 52) | §3.3 |
| 5 ter | Choix Z (fourrés, `docs/Etape-5c-refuges.md`) : résultat rapporté | ✅ rapporté : coexistence **NON atteinte** (0/8) ; survie médiane 33 min, pas mieux que le gradient seul | §3.4 |
| 5 quater | Diagnostic du bilan des prédateurs (`docs/Etape-5c-diagnostic.md`) | ✅ rapporté : ils ne manquent pas de proies ; vie d'environ une minute, 40 s d'autonomie, un petit par carnivore en moyenne | §3.5 |
| 5 quinquies | Réglage R1 (réserve gardée après une naissance) : résultat rapporté | ✅ rapporté : coexistence **NON atteinte** (0/8) ; survie médiane 24 min ; carnivores plus vieux mais moins féconds | §3.6 |
| 5 sexies | Choix P (nourriture × 2 et × 3) : résultat rapporté | ✅ rapporté : coexistence **NON atteinte** (0/8 et 0/8) ; survie médiane 8 et 38 min ; proies tenues par les prédateurs, mais les gains des carnivores montent à peine quand ils se raréfient | §3.7 |
| 5 septies | Essai de la morsure élargie (× 2, `rapport_taille_max` = 0,95) : résultat rapporté | ✅ rapporté : coexistence **NON atteinte** (0/8) ; survie médiane 4 min ; course à la taille (herbivores jusqu'à un rayon de 2) | §3.8 |
| 5 octies | Choix C (croissance des petits, `docs/Etape-5c-croissance.md`) : résultat rapporté | ✅ rapporté : coexistence **NON atteinte** (0/8) ; survie médiane ~50 min (8 min sans croissance), jusqu'à 4 h 28 ; les gains des carnivores montent quand ils se raréfient, mais deux tiers des carnivores sont tués jeunes | §3.9 |
| 5 nonies | Mesure : qui tue les jeunes carnivores | ✅ rapporté : des carnivores adultes dans plus de 8 cas sur 10 (cannibalisme), le reste par des omnivores et des herbivores à mâchoire | §3.10 |
| 5 decies | Choix 2 (reconnaître les siens, `docs/Etape-5c-reconnaitre-les-siens.md`) : résultat rapporté | ✅ rapporté : coexistence **NON atteinte**, mais **3/8** (première fois dans le monde de 100 × 100) ; survie médiane ~7 h ; les répliques qui coexistent ont des carnivores petits (rayon 1,0) qui ne mangent que des juvéniles | §3.11 |
| 5 undecies | Reconnaître les siens, prolongé à 40 h | ✅ rapporté : coexistence **NON atteinte** (0/8 à 40 h) ; les 3 répliques du §3.11 perdent leurs carnivores entre 26 h 37 et 29 h 04, par la faim | §3.12 |
| 5 duodecies | Grand monde + reconnaître les siens (40 h, `config/climat-grand-lignee.toml`) | ✅ rapporté : première coexistence sur 40 h (**2/8**), mais 6/8 échouent par conflits entre lignées rivales | §3.13 |
| 5 terdecies | **Écosystème équilibré (`config/climat-grand-equilibre.toml`, 40 h)** | ✅ **OBJECTIF ATTEINT : coexistence 8/8 à 20 h et 8/8 à 40 h** (0 réensemencement, 0 omnivore, cerveaux stabilisés à 15,7–24,2 câbles). **Étape 5 (Jalon 1) validée.** | **§3.14** |
| 6 | Protocole spontané : résultat rapporté | ✅ rapporté : pas de prédation, **pas de spécialisation** nord-sud | §3.2 |
| 7 | Documents mis à jour | ✅ | §5 |
| 8 | Rapport avec courbes par bande et captures | ⏳ courbes ici ; captures par le porteur du projet après sa décision (§4) | §3 |

## 2. Vérifications

- `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` : verts (157 tests du cœur, 48 de l'atelier).
- Gradient nul : le code d'avant est appelé tel quel ; les tests d'empreintes de référence des étapes précédentes passent sans changement.
- Gradient 0,8, 3 000 granules : environ 51 % au sud, 33 % au milieu, 16 % au nord, conformes à la théorie à 3 points près, au départ comme à la repousse (`avec_un_gradient_la_nourriture_est_plus_dense_au_sud`, `avec_un_gradient_la_repousse_suit_le_gradient_loin_des_murs`).
- Cycle fermé de l'énergie exact à chaque pas et déterminisme avec gradient et prédation (`avec_un_gradient_le_monde_reste_deterministe_et_ferme`).
- `stats.csv` : chaque herbivore, chaque carnivore et chaque granule est compté dans une bande (`une_ligne_de_stats_range_chaque_creature_dans_une_classe_et_une_tranche_de_regime`).

## 3. Démo

```
genofauna-lab evoluer --config config/climat.toml --duree 72000 --repliques 8 \
  --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 \
  --sortie target/climat-amorce
genofauna-lab evoluer --config config/climat.toml --duree 72000 --repliques 8 --sortie target/climat-spontane
python scripts/courbes-evolution.py target/climat-amorce docs/preuves-etape-5c/amorce
python scripts/courbes-evolution.py target/climat-spontane docs/preuves-etape-5c/spontane
```

Les deux protocoles ont tourné en même temps. Temps réel : 1 578 s (amorcé), 2 653 s (spontané).

### 3.1 Protocole amorcé (critère)

| Réplique | Carnivores au maximum | Carnivores réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h (5c) | Rappel 5b, 9e passage |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 63 | 84 | 16 962 | 162 / 0 / 0 | 26 min | 11 min |
| 2 | 52 | 142 | 15 063 | 169 / 0 / 0 | 9 min | 49 min |
| 3 | 45 | 95 | 13 054 | 166 / 0 / 0 | 10 min | 39 min |
| 4 | 55 | 110 | 13 704 | 161 / 0 / 0 | **91 min** | 17 min |
| 5 | 70 | 109 | 15 601 | 137 / 0 / 0 | **54 min** | 12 min |
| 6 | 63 | 44 | 19 946 | 201 / 0 / 0 | **70 min** | 6 min |
| 7 | 58 | 39 | 15 869 | 155 / 0 / 0 | 11 min | 10 min |
| 8 | 64 | 1 010 | 15 228 | 205 / 0 / 0 | **135 min** | 63 min |

(« Carnivores seuls après 8 h » : temps entre la fin du plancher des prédateurs et la disparition du dernier carnivore. Les répliques des deux passages ont les mêmes graines, mais pas la même histoire : la comparaison ligne à ligne n'a pas de sens, seules les distributions se comparent.)

- **Critère, coexistence (sans réensemencement après la 8e heure) : 0 réplique sur 8.** Comme au neuvième passage de la 5b.
- **Mais les prédateurs tiennent seuls environ 3 fois plus longtemps** : 9 à 135 min, médiane 40 min (5b : 6 à 63 min, médiane 14 min) ; plus de 50 min dans 4 répliques (1 seule en 5b).
- **Les prédateurs vivent au sud** et presque jamais au nord. Exemple, réplique 8 de 7 h à 10 h : 0 à 7 carnivores au nord, 3 à 23 au sud.
- **Le nord est bien un refuge pour les proies** : leur nombre au nord reste stable (22 à 34 dans la réplique 8) pendant que celui du sud s'effondre puis remonte (70, 50, 25, puis 54). Mais **les proies n'ont jamais été menacées d'extinction**, ni en 5b ni ici : ce sont les prédateurs qui disparaissent, dans un creux des oscillations, quand ils ont vidé le sud (réplique 8 : 33 carnivores à 9 h, 7 à 9 h 40, éteints à 10 h 15).

![Carnivores, protocole amorcé](preuves-etape-5c/amorce/population-carnivores.svg)
![Carnivores au sud](preuves-etape-5c/amorce/population-carnivores-sud.svg)
![Herbivores au nord](preuves-etape-5c/amorce/population-herbivores-nord.svg)
![Herbivores au sud](preuves-etape-5c/amorce/population-herbivores-sud.svg)

### 3.2 Protocole spontané (exploratoire) et spécialisation

- **Pas de prédation** : aucun omnivore ni carnivore, régime moyen au plus 0,08, 0 à 289 morsures. Population finale 273 à 390.
- **Les créatures se répartissent comme la nourriture** : à 20 h, 44 à 76 herbivores au nord, 126 à 203 au sud (environ 17 % au nord, pour 16 % de la nourriture). Chaque créature dispose donc à peu près de la même nourriture au nord et au sud : c'est la « distribution libre idéale » des écologues.
- **Pas de spécialisation** : à la fin, le rayon moyen (1,002 à 1,003), le nombre de paires d'yeux et le régime des herbivores sont les mêmes au nord et au sud, dans les deux protocoles. Dans la réplique 7, où les créatures ont 2 paires d'yeux, elles en ont 2 partout. Deux raisons : la nourriture par créature est la même partout (aucune pression différente), et les créatures traversent le monde de 100 × 100 en une vie (brassage).

![Herbivores au nord, spontané](preuves-etape-5c/spontane/population-herbivores-nord.svg)
![Herbivores au sud, spontané](preuves-etape-5c/spontane/population-herbivores-sud.svg)

Les autres courbes (classes, régime, rayon par bande) sont dans `docs/preuves-etape-5c/amorce` et `docs/preuves-etape-5c/spontane`.

### 3.3 Choix X : gradient dans le grand monde (200 × 200)

Décidé par le porteur du projet le 9 décembre 2026. Monde `config/climat-grand.toml` : `config/predation-grand.toml` (dixième passage de la 5b, choix W, même densité que `predation.toml`) avec `gradient_nord_sud = 0.8`, rien d'autre. Protocole amorcé : 380 proies-5a et 20 prédateurs-amorces, 8 répliques de 20 h, plancher de prédateurs jusqu'à 8 h. Calcul : 1 h 42.

```
genofauna-lab evoluer --config config/climat-grand.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:380 --population-depart genomes/predateur-amorce.json:20 --sortie target/climat-grand
```

Survie des carnivores après la fin du plancher (8 h), par réplique :

| Monde | Répliques 1 à 8 | Médiane |
| --- | --- | --- |
| 100 × 100 avec gradient (§3.1) | 26 · 9 · 10 · 91 · 54 · 70 · 11 · 135 min | ~40 min |
| 200 × 200 sans gradient (5b, choix W) | 75 · 236 · 76 · 38 · 24 · 74 · 92 · 66 min | ~1 h 15 |
| **200 × 200 avec gradient (X)** | **213 · 59 · 161 · 144 · 17 · 352 · 15 · 5 min** | **~1 h 40** |

- **Coexistence NON atteinte** (0/8) : les carnivores s'éteignent dans toutes les répliques, au plus tard à 13 h 52 (réplique 6). À 20 h, il reste 750 à 1 090 herbivores, aucun omnivore ni carnivore.
- **Les effets ne se cumulent pas** : la médiane gagne un peu (1 h 40 contre 1 h 15), mais la dispersion devient beaucoup plus grande (5 min à près de 6 h). Le gradient rend le sort des prédateurs plus aléatoire, pas plus sûr.
- **Mêmes répartitions qu'au §3.1** : les carnivores vivent au sud (3 à 10 fois plus qu'au nord) ; les herbivores du nord restent stables (60 à 90) pendant la prédation, mais ne descendent pas assez vite au sud pour nourrir les prédateurs dans les creux.
- **Une trace de spécialisation, liée à la prédation** : de 1 h à 9 h, tant que les prédateurs sont là, les herbivores du sud sont plus gros (rayon moyen 1,10 à 1,25) que ceux du nord (1,01 à 1,08), avec un peu plus d'yeux. La différence disparaît après l'extinction des prédateurs : à 18-20 h, rayon 1,003, yeux et régime identiques au nord et au sud. C'est la pression des prédateurs, plus forte au sud, qui la crée, pas la nourriture.

![Carnivores, grand monde](preuves-etape-5c/grand/population-carnivores.svg)
![Carnivores au sud, grand monde](preuves-etape-5c/grand/population-carnivores-sud.svg)
![Rayon des herbivores au nord, grand monde](preuves-etape-5c/grand/rayon-herbivores-nord.svg)
![Rayon des herbivores au sud, grand monde](preuves-etape-5c/grand/rayon-herbivores-sud.svg)

Les autres courbes sont dans `docs/preuves-etape-5c/grand`.

### 3.4 Choix Z : les fourrés (refuges des petites proies)

Décidé par le porteur du projet le 9 décembre 2026 ; cadrage `docs/Etape-5c-refuges.md`. Monde `config/climat-refuges.toml` : `config/climat.toml` (100 × 100, gradient 0,8) avec 4 fourrés de 14 × 14, murs de 2, passages de 2,3, centrés en (25, 25), (75, 25), (25, 75) et (75, 75) ; intérieurs de 10 × 10, soit 4 % du monde. Un prédateur capable de mordre ne passe pas. Protocole amorcé du §3.1 (95 proies-5a, 5 prédateurs-amorces, 8 répliques de 20 h, plancher jusqu'à 8 h). Calcul : 22 min.

```
genofauna-lab evoluer --config config/climat-refuges.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/climat-refuges
```

| Réplique | Carnivores au maximum | Carnivores réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h |
| --- | --- | --- | --- | --- | --- |
| 1 | 65 | 183 | 14 749 | 158 / 0 / 0 | 39 min |
| 2 | 42 | 270 | 11 260 | 205 / 0 / 0 | 34 min |
| 3 | 60 | 298 | 15 301 | 143 / 0 / 0 | 8 min |
| 4 | 51 | 199 | 15 914 | 186 / 0 / 0 | **100 min** |
| 5 | 42 | 287 | 12 179 | 167 / 0 / 0 | 32 min |
| 6 | 49 | 232 | 11 597 | 122 / 0 / 0 | 12 min |
| 7 | 42 | 182 | 14 788 | 115 / 0 / 0 | **71 min** |
| 8 | 60 | 81 | 15 728 | 113 / 0 / 0 | 13 min |

- **Critère, coexistence : 0 réplique sur 8.** Survie des carnivores après le plancher : 8 à 100 min, médiane 33 min, contre 40 min avec le gradient seul (§3.1). Les fourrés n'apportent rien de mesurable.
- **Les fourrés fonctionnent comme prévu** : 1 à 13 herbivores à l'intérieur à chaque relevé (environ 5 % des herbivores) ; aucun carnivore capable de mordre n'y entre (2 petits carnivores, inoffensifs, dans la réplique 8 à 1 h). La nourriture qui y pousse est vite mangée : 0 à 9 granules à l'intérieur.
- **Pas de spécialisation** : les proies ne deviennent pas plus petites pour profiter des fourrés ; à 18-20 h, rayon moyen des herbivores 1,002 à 1,004 partout, comme sans fourré.
- **Les prédateurs meurent alors que les proies sont encore là** : réplique 4 à 9 h, 81 herbivores pour 6 carnivores, éteints 40 min plus tard ; dans toutes les répliques, 87 à 121 herbivores vivent dans le monde au dernier relevé où un carnivore est encore en vie. Les prédateurs ne manquent pas de proies au sens strict ; ils n'arrivent plus à en vivre quand leur densité baisse. C'est l'hypothèse 1 du §4, vérifiée pour la troisième fois : protéger les proies ne peut pas aider, puisqu'elles ne sont jamais menacées. Le bilan d'énergie des prédateurs (ce que rapporte une proie, ce que coûtent la recherche, la mâchoire et un gros corps) est la piste suivante.

![Carnivores, fourrés](preuves-etape-5c/refuges/population-carnivores.svg)
![Herbivores dans les fourrés](preuves-etape-5c/refuges/population-dans-fourres.svg)
![Granules dans les fourrés](preuves-etape-5c/refuges/granules-dans-fourres.svg)

Les autres courbes sont dans `docs/preuves-etape-5c/refuges`. Les rejeux, pour les captures, sont dans `target/climat-refuges/replique-<n>/` (fenêtres de chaque heure).

### 3.5 Diagnostic du bilan des prédateurs

Cadrage `docs/Etape-5c-diagnostic.md`, validé par le porteur du projet le 9 décembre 2026. Aucune règle changée : chaque créature tient un bilan d'énergie (cœur), et `evoluer` écrit celui des carnivores dans `bilans-carnivores.csv`. Démo : le protocole amorcé du §3.1 (`config/climat.toml`), rejoué. **Les 72 colonnes de `stats.csv` du §3.1 sont identiques octet pour octet dans les 8 répliques** : les compteurs n'ont rien changé. Analyse : `python scripts/bilan-predateurs.py target/diagnostic`, sortie complète dans `docs/preuves-etape-5c/diagnostic/bilan-predateurs.md`.

36 367 carnivores relevés en tout ; 99,6 % meurent de faim, 0,4 % sont tués.

| Mesure | Pendant le plancher (avant 8 h) | Après | 30 dernières minutes |
| --- | --- | --- | --- |
| Carnivores relevés | 31 747 | 4 620 | 1 171 |
| Âge médian à la mort | 87 s | 66 s | 73 s |
| Petits par carnivore (moyenne) | 0,97 | 1,01 | 0,99 |
| Sans aucun petit | 48 % | 49 % | 49 % |
| Gains par seconde de vie | 1,38 | 1,64 | 1,67 |
| Dépenses par seconde de vie | 1,15 | 1,33 | 1,39 |
| Dons aux petits par seconde de vie | 0,64 | 0,82 | 0,76 |
| Part des sorties donnée aux petits | 36 % | 38 % | 35 % |
| Jamais mordu une proie | 26 % | 29 % | 25 % |
| Naissance → première proie (médiane) | 17 s | 16 s | 15 s |
| Mort de faim : temps depuis la dernière proie (médiane) | 39 s | 31 s | 31 s |
| Mort de faim : proies à portée de vue (médiane) | 3 | 3 | 3 |

Ce que cela dit :

1. **Les prédateurs ne manquent pas de proies, même à la fin.** Dans les 30 dernières minutes avant l'extinction, un carnivore gagne autant par seconde (1,67) qu'avant (1,38 à 1,64), et celui qui meurt de faim a encore 3 proies à portée de vue (médiane). Les proies sont là, elles fuient (étape 5b), et les rater quelques fois suffit à mourir.
2. **Leur vie est très courte : environ une minute.** Un carnivore naît avec 50 de réserve et dépense environ 1,3 par seconde : il tient **une quarantaine de secondes** sans proie. Les morts de faim ont justement mangé leur dernière proie 31 à 39 s plus tôt.
3. **La reproduction les épuise.** 36 % de tout ce qui sort d'un carnivore va à ses petits : un petit coûte 80 au parent (50 de réserve, 20 de corps, 10 de coût) dès que sa réserve atteint 100. Le parent repart avec 20 à 70, soit 15 à 50 s d'autonomie.
4. **Chaque carnivore laisse en moyenne un petit, ni plus ni moins** (0,97 à 1,01). La moitié meurt sans petit, l'autre moitié en a deux ou plus. Une population où chacun se remplace tout juste n'a aucune marge : ses effectifs font une marche au hasard, et quelques dizaines d'individus finissent toujours par tomber à zéro. C'est ce qui arrive après la fin du plancher, sans crise de nourriture. *(Corrigé au §3.6 : un petit en moyenne est vrai de toute population qui dure ; la vraie lacune est l'absence de force de rappel.)*
5. **L'inégalité existe mais n'est pas la cause** : les 10 % meilleurs prennent 38 à 40 % des gains, et la moitié des carnivores gagnent plus qu'ils ne dépensent, à chaque période.

**Réponse à la question du diagnostic** : les carnivores ne meurent pas faute de proies, mais parce qu'ils vivent au jour le jour. Une réserve de quarante secondes, et une reproduction qui la vide, font que chacun ne laisse qu'un petit en moyenne ; la population ne croît pas, et le hasard l'éteint.

Réglages possibles, **soumis au porteur du projet, non appliqués** (§4) :

- **R1. Garder une réserve après la naissance** : ne se reproduire que si la réserve, une fois le petit payé, reste au moins égale à celle d'un nouveau-né (50). Pour un prédateur-amorce, cela revient à attendre 130 au lieu de 100. Une règle du monde, qui vaut pour toutes les créatures (les herbivores aussi).
- **R2. Un seuil de reproduction propre à chaque génome**, qui mute et que l'évolution choisit : les prédateurs pourraient apprendre seuls à attendre plus longtemps. Plus de code (un gène de plus, nouvelle version des génomes).
- **R3. Une plus grande réserve possible** (`energie_max`, 150 aujourd'hui) : une grosse proie ne serait plus perdue au-delà du plafond. Un simple paramètre, mais il vaut pour tous.

### 3.6 Réglage R1 : garder une réserve après une naissance

Choisi par le porteur du projet le 9 décembre 2026. Monde `config/climat-reserve.toml` : `config/climat.toml` avec `reserve_apres_naissance = 50` (un parent ne se reproduit que s'il lui reste au moins 50 une fois le petit payé ; 130 au lieu de 100 pour un prédateur-amorce). Protocole amorcé du §3.1, 8 répliques de 20 h. Calcul : 25 min. Bilans : `docs/preuves-etape-5c/reserve/bilan-predateurs.md`.

| Réplique | Carnivores au maximum | Réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h |
| --- | --- | --- | --- | --- | --- |
| 1 | 63 | 98 | 12 041 | 172 / 0 / 0 | 13 min |
| 2 | 82 | 28 | 21 035 | 151 / 0 / 0 | **90 min** |
| 3 | 65 | 36 | 16 756 | 117 / 0 / 0 | 22 min |
| 4 | 74 | 139 | 16 498 | 145 / 0 / 0 | **73 min** |
| 5 | 65 | 170 | 10 475 | 255 / 0 / 0 | 27 min |
| 6 | 77 | 250 | 14 584 | 192 / 0 / 0 | 21 min |
| 7 | 62 | 183 | 9 522 | 188 / 0 / 0 | 3 min |
| 8 | 57 | 82 | 14 948 | 198 / 0 / 0 | 27 min |

| Bilans après le plancher | Diagnostic (§3.5, sans R1) | R1 |
| --- | --- | --- |
| Âge médian à la mort | 66 s | 95 s |
| Mort de faim : temps depuis la dernière proie | 31 s | 57 s |
| Part des sorties donnée aux petits | 38 % | 31 % |
| Sans aucun petit | 49 % | 60 % |
| Petits par carnivore (moyenne) | 1,01 | 1,02 |

- **Critère, coexistence : 0 réplique sur 8.** Survie des carnivores après le plancher : 3 à 90 min, médiane 24 min, contre 40 min sans R1 (§3.1) : pas de progrès (l'écart est dans la dispersion habituelle d'une réplique à l'autre).
- **R1 fait ce qu'il promet, pour l'individu** : les carnivores vivent 40 % plus longtemps (95 s contre 66 s) et tiennent près d'une minute sans proie (57 s contre 31 s).
- **Mais la population n'y gagne rien** : 60 % des carnivores meurent maintenant sans petit (49 % avant), parce qu'il faut atteindre 130 pour se reproduire. Le nombre moyen de petits reste 1,0.
- **Herbivores** : presque pas d'effet visible (111 herbivores en moyenne à 9-10 h sans R1, 114 avec ; population finale 117 à 255, contre 137 à 205 au §3.1).

**Correction du diagnostic (§3.5, point 4).** « Un petit par carnivore en moyenne » n'est pas une cause : c'est vrai de **toute** population qui dure, puisqu'elle ne grandit ni ne s'éteint en moyenne. Ce qui manque est ailleurs : une **force de rappel**. Dans les modèles où proies et prédateurs coexistent, quand les prédateurs deviennent rares, les proies prolifèrent, chaque prédateur en attrape davantage, et il laisse plus d'un petit : la population remonte. Ici, deux mesures montrent que ce rappel n'existe pas :

1. **Le gain d'un carnivore ne dépend presque pas du nombre de proies** (1,3 à 1,5 par seconde de 30 à 120 herbivores, `docs/Etape-5c-diagnostic.md` §2), et il ne monte pas quand les carnivores se raréfient (1,64 à 1,67 dans les 30 dernières minutes, contre 1,38 pendant le plancher).
2. **Les proies ne prolifèrent pas quand les prédateurs disparaissent** : elles sont limitées par la nourriture, autour de 110 à 120 à 9-10 h, puis 120 à 250 à la fin. Les prédateurs n'en retirent jamais qu'une petite part.

Les effectifs de carnivores font donc une marche au hasard sans rien qui les ramène, et finissent à zéro. Le grand monde (§3.3 : médiane 1 h 40, jusqu'à près de 6 h) va dans le sens de cette explication : quand les proies sont plus dispersées, la rencontre compte davantage, et la rareté des prédateurs commence à profiter aux survivants.

### 3.7 Choix P : plus de nourriture (× 2 et × 3)

Choisi par le porteur du projet le 9 décembre 2026, pour mettre à l'épreuve l'explication du §3.6 : avec plus de nourriture, les proies devraient être limitées par les prédateurs et non plus par la nourriture, et la rareté des prédateurs devrait profiter aux survivants. Mondes `config/climat-abondance-x2.toml` et `config/climat-abondance-x3.toml` : `config/climat.toml` avec `debit_nourriture = 40` ou `60` (20 dans `climat.toml`) et `population_max = 1000`. Aucune règle changée (R1 n'est pas appliqué). Protocole amorcé du §3.1, 8 répliques de 20 h. Calcul : 72 min (× 2) et 2 h 28 (× 3). Courbes et bilans : `docs/preuves-etape-5c/abondance-x2` et `docs/preuves-etape-5c/abondance-x3`.

Nourriture × 2 :

| Réplique | Carnivores au maximum | Réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h |
| --- | --- | --- | --- | --- | --- |
| 1 | 112 | 440 | 28 039 | 373 / 0 / 0 | 7 min |
| 2 | 123 | 202 | 43 043 | 261 / 0 / 0 | **86 min** |
| 3 | 122 | 182 | 37 477 | 351 / 0 / 0 | 10 min |
| 4 | 127 | 576 | 22 988 | 433 / 0 / 0 | 2 min |
| 5 | 117 | 227 | 31 444 | 383 / 0 / 0 | 7 min |
| 6 | 119 | 47 | 46 663 | 311 / 0 / 0 | **85 min** |
| 7 | 110 | 272 | 42 831 | 283 / 0 / 0 | 1 min |
| 8 | 114 | 165 | 33 150 | 477 / 0 / 0 | **63 min** |

Nourriture × 3 :

| Réplique | Carnivores au maximum | Réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h |
| --- | --- | --- | --- | --- | --- |
| 1 | 155 | 380 | 68 074 | 534 / 0 / 0 | **83 min** |
| 2 | 165 | 260 | 59 253 | 627 / 0 / 0 | 49 min |
| 3 | 143 | 495 | 37 727 | 735 / 0 / 0 | 6 min |
| 4 | 100 | 487 | 47 973 | 682 / 0 / 0 | 20 min |
| 5 | 187 | 318 | 48 605 | 445 / 0 / 0 | 21 min |
| 6 | 175 | 204 | 47 853 | 551 / 0 / 0 | **98 min** |
| 7 | 160 | 73 | 55 171 | 388 / 0 / 0 | 36 min |
| 8 | 151 | 698 | 39 396 | 861 / 0 / 0 | 41 min |

| Bilans des carnivores | Diagnostic (§3.5) | × 2, plancher | × 2, après | × 3, plancher | × 3, après | × 3, 30 dernières minutes |
| --- | --- | --- | --- | --- | --- | --- |
| Gains par seconde de vie | 1,38 → 1,64 | 1,83 | 1,58 | 2,11 | 2,34 | 2,46 |
| Âge médian à la mort | 87 s → 66 s | 64 s | 81 s | 53 s | 50 s | 46 s |
| Petits par carnivore (moyenne) | 1,0 | 0,99 | 1,01 | 0,99 | 1,01 | 1,00 |
| Sans aucun petit | 48-49 % | 45 % | 45 % | 42 % | 39 % | 40 % |
| Mort de faim : proies à portée de vue (médiane) | 3 | 4 | 1 | 5 | 8 | 7 |

- **Critère, coexistence : 0 réplique sur 8, dans les deux cas.** Survie des carnivores après le plancher : 1 à 86 min (médiane 8 min) avec × 2, 6 à 98 min (médiane 38 min) avec × 3, contre 40 min au §3.1. Plus de nourriture n'aide pas les prédateurs.
- **La première condition est remplie : les proies sont maintenant tenues par les prédateurs.** Une fois les carnivores éteints, les herbivores doublent environ (moyenne des 8 répliques, entre 8 h, prédateurs présents, et 20 h, prédateurs éteints : × 2, de 151 à 359 ; × 3, de 226 à 603).
- **La seconde ne l'est presque pas : la rareté profite peu aux survivants.** Les gains par seconde d'un carnivore montent à peine après le plancher avec × 3 (2,11 → 2,34 → 2,46) et baissent même avec × 2 (1,83 → 1,58). Le nombre moyen de petits reste 1,0.
- **Les proies grossissent en présence des prédateurs.** Le rayon moyen des herbivores monte entre 1,05 et 1,7 pendant le plancher, et retombe à 1,00 quand les carnivores ont disparu. Grossir protège : un carnivore ne mord qu'une proie d'au plus 0,8 fois sa taille. C'est une réponse évolutive des proies, qui affaiblit d'autant le rappel attendu.
- **Les omnivores ne s'installent pas** : présents par moments (jusqu'à plus d'une centaine dans une réplique × 3), ils ont disparu de toutes les répliques à la fin.

**Hypothèse (à vérifier, non démontrée).** Les effectifs de carnivores se comportent comme un tirage au hasard sans pente : un petit en moyenne, mais 40 à 47 % sans aucun petit, et une génération par minute environ. Dans un tel jeu, une population de N individus s'éteint en un temps de l'ordre de N générations. Avec les 5 à 80 carnivores restant à la fin du plancher, cela donne quelques minutes à une heure et demie : c'est l'ordre de grandeur de tous les essais (§3.1 à §3.7). Pour durer, il faudrait des populations de prédateurs bien plus grandes, des générations bien plus longues (moins de petits, plus gros, plus tard), ou un rappel nettement plus fort que celui mesuré ici.

### 3.8 Essai de la morsure élargie (nourriture × 2, `rapport_taille_max` = 0,95)

Lancé le 10 décembre 2026 au matin, à l'initiative du porteur du projet, pour vérifier si les carnivores s'éteignent parce que les proies grossissent hors de portée (§3.7). Monde `config/climat-abondance-x2-morsure.toml` : `config/climat-abondance-x2.toml` avec `rapport_taille_max = 0.95` au lieu de 0,8 (un carnivore mord une proie jusqu'à 0,95 fois sa taille). Aucune règle changée : c'est un paramètre existant. Protocole amorcé du §3.1, 8 répliques de 20 h. Calcul : 68 min. Courbes et bilans : `docs/preuves-etape-5c/morsure`.

```
genofauna-lab evoluer --config config/climat-abondance-x2-morsure.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/climat-abondance-x2-morsure
```

| Réplique | Carnivores au maximum | Réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h |
| --- | --- | --- | --- | --- | --- |
| 1 | 83 | 3 406 | 34 658 | 115 / 0 / 0 | 1 min |
| 2 | 92 | 2 180 | 49 589 | 129 / 0 / 0 | **181 min** |
| 3 | 100 | 530 | 49 239 | 116 / 0 / 0 | **55 min** |
| 4 | 87 | 2 682 | 32 154 | 130 / 0 / 0 | 2 min |
| 5 | 118 | 4 131 | 39 498 | 123 / 0 / 0 | 0 min |
| 6 | 84 | 1 136 | 45 153 | 135 / 0 / 0 | 28 min |
| 7 | 93 | 3 737 | 40 926 | 162 / 0 / 0 | 0 min |
| 8 | 99 | 910 | 42 991 | 177 / 0 / 0 | 5 min |

| Mesure | × 2, morsure 0,8 (§3.7) | × 2, morsure 0,95 |
| --- | --- | --- |
| Survie des carnivores après le plancher | 0 à 85 min, médiane ~8 min | 0 à 181 min, médiane ~4 min |
| Carnivores réensemencés pendant le plancher | 47 à 576 | 530 à 4 131 |
| Rayon moyen des herbivores à 8 h | 1,05 à 1,37 | 1,75 à 2,07 |
| Rayon moyen des herbivores, dernière heure | 1,003 | 1,12 à 2,04 |
| Herbivores à la fin (20 h) | 261 à 477 | 115 à 177 |
| Carnivores tués pendant le plancher (bilans) | 1 268 sur 76 741 (2 %) | 15 978 sur 61 809 (26 %) |
| Petits par carnivore pendant le plancher | 0,99 | 0,71 |

- **Critère, coexistence : 0 réplique sur 8.** Mordre plus gros n'aide pas : la survie médiane baisse (4 min contre 8), et il faut dix fois plus de réensemencements pour tenir le plancher.
- **Course à la taille** : les herbivores grossissent jusqu'à un rayon de 2 environ (contre 1,5 au plus avec 0,8), et les carnivores suivent (rayon moyen 1,7 à 2,2). Le gène `rayon` est borné à 2,5 : un carnivore de 2,5 ne mord qu'une proie d'au plus 2,375, et la course finit à l'avantage des proies.
- **Les herbivores restent gros après l'extinction des carnivores** dans 6 répliques sur 8 (1,56 à 2,04 dans la dernière heure), alors qu'ils revenaient à 1,0 avec 0,8. Plus gros, ils sont moins nombreux : 115 à 177 à la fin, contre 261 à 477.
- **Un quart des carnivores sont tués pendant le plancher** (26 %, contre 2 %) : à 0,95, une créature mord une autre à peine plus petite qu'elle, si bien que les carnivores se mordent probablement entre eux. Ils laissent moins de petits (0,71 en moyenne pendant le plancher).
- **Ce que cela montre** : la fuite par la taille est réelle dans les mondes riches. Mais la combattre en changeant le seuil de morsure ne fait que déplacer la course, et coûte cher aux prédateurs eux-mêmes. Une proie naît aujourd'hui directement à sa taille adulte : aucun âge de sa vie n'est vulnérable. C'est l'idée du cadrage suivant, la croissance des petits (`docs/Etape-5c-croissance.md`).

![Carnivores, morsure 0,95](preuves-etape-5c/morsure/population-carnivores.svg)
![Rayon des herbivores, morsure 0,95](preuves-etape-5c/morsure/rayon-herbivores.svg)

### 3.9 Choix C : la croissance des petits

Décidé par le porteur du projet le 10 décembre 2026 ; cadrage `docs/Etape-5c-croissance.md`. Nouvelle règle du monde : un petit né d'une reproduction naît à la moitié de sa taille adulte et grandit en ligne droite pendant 30 s ; il ne se reproduit pas avant d'être adulte ; masse, coûts et énergie du corps sont ceux de l'adulte dès la naissance. Monde `config/climat-croissance.toml` : `config/climat-abondance-x2.toml` (§3.7, nourriture × 2, morsure à 0,8) avec la section `[croissance]`, rien d'autre. Protocole amorcé du §3.1, 8 répliques de 20 h. Calcul : 48 min. Courbes et bilans : `docs/preuves-etape-5c/croissance`.

```
genofauna-lab evoluer --config config/climat-croissance.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/climat-croissance
```

| Réplique | Carnivores au maximum | Réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h |
| --- | --- | --- | --- | --- | --- |
| 1 | 87 | 537 | 62 172 | 441 / 0 / 0 | 39 min |
| 2 | 92 | 81 | 55 054 | 386 / 0 / 0 | 15 min |
| 3 | 68 | 318 | 61 057 | 461 / 0 / 0 | 20 min |
| 4 | 76 | 39 | 76 275 | 363 / 0 / 0 | **268 min** |
| 5 | 84 | 277 | 54 529 | 375 / 0 / 0 | **120 min** |
| 6 | 84 | 109 | 64 137 | 272 / 0 / 0 | **62 min** |
| 7 | 51 | 452 | 33 939 | 540 / 0 / 0 | 6 min |
| 8 | 83 | 17 | 81 623 | 210 / 0 / 0 | **132 min** |

| Mesure | × 2 (§3.7) | × 2 + croissance |
| --- | --- | --- |
| Survie des carnivores après le plancher | 0 à 85 min, médiane ~8 min | 6 à 268 min, médiane ~50 min |
| Rayon des herbivores au plus haut, pendant le plancher | 1,45 à 1,68 | 1,29 à 1,45 |
| Proies tuées qui étaient juvéniles | — | 65 à 82 % |
| Carnivores : gains par seconde de vie (plancher → après → 30 dernières minutes) | 1,83 → 1,58 → 1,69 | 2,34 → 2,66 → 2,68 |
| Carnivores : âge médian à la mort | 64 s | 10 s |
| Carnivores tués (et non morts de faim) | 2 % | 67 % |
| Carnivores morts avant leur taille adulte | — | 68 % |
| Petits par carnivore ; sans aucun petit | 1,0 ; 45 % | 1,0 ; 78 % |

- **Critère, coexistence : 0 réplique sur 8.** Les carnivores s'éteignent dans toutes les répliques, au plus tard vers 12 h 30 (réplique 4).
- **Mais c'est le meilleur résultat dans le monde de 100 × 100** : survie médiane d'environ 50 min (8 min sans la croissance, 40 min au mieux jusqu'ici, §3.1), et 4 h 28 dans la réplique 4 (135 min au mieux jusqu'ici). Seul le grand monde (§3.3) a fait plus long.
- **Le mécanisme visé fonctionne** : les deux tiers à quatre cinquièmes des proies tuées sont des juvéniles ; les proies grossissent moins (rayon au plus 1,29 à 1,45, contre 1,45 à 1,68) ; les gains d'un carnivore sont plus hauts (2,3 à 2,7 par seconde de vie, contre 1,6 à 1,8) et, pour la première fois, **ils montent quand les carnivores se raréfient** (2,34 pendant le plancher, 2,66 après). C'est la force de rappel qui manquait, mais elle reste faible.
- **Le prix : les jeunes carnivores se font manger.** Deux tiers des carnivores meurent tués, presque tous avant d'être adultes, et l'âge médian à la mort tombe à 10 s. Seules les créatures à mâchoire mordent, et les omnivores sont rares : ce sont donc, très probablement, d'autres carnivores qui les tuent (non mesuré directement : le bilan ne note pas la classe du mordeur). Un jeune carnivore-amorce (0,75 à la naissance) reste à portée d'un adulte de 1,5 pendant ses 18 premières secondes. Résultat : 78 % des carnivores meurent sans petit, et la minorité qui atteint l'âge adulte en a beaucoup ; la moyenne reste à 1.
- **Les carnivores restent peu nombreux après le plancher** : dans la réplique 4, ils oscillent entre 0 et 18 de 8 h à 12 h 30 et repartent plusieurs fois de presque rien. Avec si peu d'individus, le hasard finit par les éteindre (hypothèse du §3.7).
- **Après l'extinction**, les herbivores reviennent à un rayon de 1,00, et doublent ou presque (210 à 540 à 20 h), comme au §3.7.

![Carnivores, croissance](preuves-etape-5c/croissance/population-carnivores.svg)
![Part des tuées qui étaient juvéniles](preuves-etape-5c/croissance/tuees-juveniles.svg)
![Carnivores juvéniles](preuves-etape-5c/croissance/juveniles-carnivores.svg)
![Rayon des herbivores, croissance](preuves-etape-5c/croissance/rayon-herbivores.svg)

### 3.10 Qui tue les jeunes carnivores ?

Mesure choisie par le porteur du projet le 10 décembre 2026, après le §3.9, sans changer de règle : le relevé d'un carnivore tué donne maintenant son tueur (classe, rayon actuel, juvénile ou non). La démo du §3.9 est rejouée telle quelle : ses 8 `stats.csv` sont identiques octet par octet (la mesure ne change rien à la simulation). Bilan complet : `docs/preuves-etape-5c/croissance/bilan-predateurs.md`.

| Carnivores tués juvéniles | Pendant le plancher | Après | 30 dernières minutes |
| --- | --- | --- | --- |
| Nombre | 63 258 | 6 053 | 1 810 |
| … tués par un carnivore | 85 % | 84 % | 83 % |
| … tués par un omnivore | 10 % | 9 % | 4 % |
| … tués par un herbivore (à mâchoire) | 5 % | 8 % | 13 % |
| Tueurs adultes (toutes classes) | 92 % environ | 91 % environ | 90 % environ |
| Rayon médian d'un tueur carnivore | 1,50 | 1,56 | 1,56 |

- **L'hypothèse du §3.9 est confirmée** : les jeunes carnivores sont tués, dans plus de huit cas sur dix, par des **carnivores adultes** de la taille du prédateur-amorce (rayon médian 1,5 à 1,56). C'est du cannibalisme : un carnivore adulte de 1,5 mord tout ce qui ne dépasse pas 1,2, ses propres petits compris pendant leurs 18 premières secondes.
- Le reste vient des omnivores et, de plus en plus vers la fin, d'**herbivores à mâchoire** (régime faible, mais mâchoire présente) : 13 % des jeunes carnivores tués dans les 30 dernières minutes.
- Les carnivores adultes tués sont rares (686 pendant le plancher, 20 après), presque tous par de plus gros carnivores (rayon médian 1,84 à 1,97).
- **Ce que cela veut dire** : la croissance a rendu les petits des proies accessibles (§3.9), mais elle a fait de même pour les petits des prédateurs, et ce sont les prédateurs eux-mêmes qui les mangent. Rien, dans les règles actuelles, ne distingue un petit de son espèce d'une proie : la vue ne connaît que « petite créature » et « danger ».

### 3.11 Choix 2 : reconnaître les siens

Décidé par le porteur du projet le 10 décembre 2026 après le §3.10 ; cadrage `docs/Etape-5c-reconnaitre-les-siens.md`. Nouvelle règle du monde : une créature ne mord pas une créature de sa lignée (même fondateur), et ne la voit ni comme « petite créature » ni comme « danger ». Monde `config/climat-lignee.toml` : `config/climat-croissance.toml` (§3.9) avec `epargner_sa_lignee = true`, rien d'autre. Protocole amorcé du §3.1, 8 répliques de 20 h. Calcul : 72 min (en même temps que le rejeu ci-dessous). Courbes et bilan : `docs/preuves-etape-5c/lignee`.

```
genofauna-lab evoluer --config config/climat-lignee.toml --duree 72000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/climat-lignee
```

**D'abord, la mesure sur le §3.9.** La démo du §3.9 est rejouée avec la nouvelle colonne `tueur_meme_lignee` : ses 8 `stats.csv` sont identiques octet par octet. Sans la règle, **80 % des jeunes carnivores tués pendant le plancher, 92 % après, et 86 % dans les 30 dernières minutes, le sont par leur propre lignée**, omnivores et herbivores à mâchoire compris (eux aussi descendent souvent des prédateurs-amorces). Le cannibalisme du §3.10 est donc presque entièrement familial. Bilan mis à jour : `docs/preuves-etape-5c/croissance/bilan-predateurs.md`.

**Ensuite, la démo avec la règle :**

| Réplique | Carnivores au maximum | Réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h | Rayon des carnivores à 8 h |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 115 | 5 | 82 754 | 197 / 0 / 27 | **vivants à 20 h** | 1,01 |
| 2 | 119 | 0 | 107 973 | 176 / 0 / 31 | **vivants à 20 h** | 1,02 |
| 3 | 98 | 80 | 54 060 | 304 / 0 / 0 | 210 min | 1,56 |
| 4 | 107 | 24 | 43 971 | 390 / 0 / 0 | 202 min | 1,55 |
| 5 | 121 | 30 | 35 771 | 509 / 0 / 0 | 19 min | 1,29 |
| 6 | 139 | 545 | 72 201 | 508 / 0 / 0 | **485 min** | 1,48 |
| 7 | 114 | 2 | 110 130 | 142 / 0 / 68 | **vivants à 20 h** | 1,00 |
| 8 | 110 | 81 | 63 473 | 403 / 0 / 0 | **358 min** | 1,41 |

| Mesure | Croissance (§3.9) | Croissance + lignée |
| --- | --- | --- |
| Répliques avec des carnivores à 20 h | 0 / 8 | **3 / 8** |
| Survie des carnivores après le plancher | 6 à 268 min, médiane ~50 min | 19 min à « vivants », médiane ~7 h |
| Carnivores tués par leur propre lignée (après le plancher) | 92 % des jeunes tués | 0 % |
| Carnivores tués (et non morts de faim), après le plancher | 64 % | 10 % |
| Carnivores morts avant leur taille adulte, après le plancher | 68 % | 14 % |
| Carnivores : âge médian à la mort, après le plancher | 11 s | 77 s |
| Carnivores : gains par seconde de vie (plancher → après → 30 dernières minutes) | 2,34 → 2,66 → 2,68 | 1,46 → 1,37 → 1,98 |
| Rayon le plus bas des carnivores, sur la réplique | 1,26 à 1,45 | 1,00 à 1,24 |

- **Critère, coexistence : 3 répliques sur 8.** Non atteint (il en faut 6), mais c'est **la première fois** dans le monde de 100 × 100 que des carnivores tiennent jusqu'à 20 h sans réensemencement, et ils sont nombreux : 27, 31 et 68 à la fin.
- **Dans ces trois répliques, les populations oscillent et se rétablissent**, sans s'éteindre : de 68 à 14 puis 27 carnivores (réplique 1), de 90 à 38 puis 58 (réplique 2), de 68 à 25 puis 68 (réplique 7), pendant que les herbivores restent entre 125 et 200 environ. Dans les 5 autres, les herbivores montent à 300 à 500 après l'extinction.
- **La règle fait exactement ce qu'elle visait** : après le plancher, plus aucun carnivore n'est tué par un autre carnivore. Il ne reste comme tueurs que des herbivores à mâchoire adultes (rayon médian 1,0), et les carnivores meurent surtout de faim (90 %). Ils vivent 7 fois plus longtemps (âge médian 77 s), mais gagnent moins par seconde de vie, parce qu'ils sont plus nombreux à se partager les proies.
- **Effet inattendu : des carnivores petits.** Dans les trois répliques qui coexistent, les carnivores sont descendus au rayon minimal de 1,0 entre 2 h et 8 h, et y restent. Un carnivore de 1,0 ne mord que ce qui ne dépasse pas 0,8 : **il ne mange plus que des petits juvéniles**, puisque les herbivores adultes ont un rayon de 1,0 et que leurs petits naissent à 0,5. Sans la règle, cela n'arrive jamais (rayon le plus bas 1,26 à 1,45) : un petit carnivore était la proie des gros de sa famille. Dans les répliques qui s'éteignent, les carnivores sont restés gros (1,29 à 1,56 à 8 h) ; la réplique 6, où ils ont rapetissé à 1,14 vers 10 h, a tenu 8 h.
- **Ce que cela veut dire** : la combinaison croissance + lignée a ouvert une niche nouvelle, celle du **petit prédateur de petits**. Il ne peut pas vider la population de proies, puisque les adultes lui échappent, et sa nourriture se reconstitue avec les naissances des proies. C'est une force de rappel structurelle. Mais il faut que les carnivores l'atteignent avant que le hasard ne les éteigne, et ils ne l'ont fait que dans 3 à 4 répliques sur 8.
- **Après l'extinction**, comme au §3.9, les herbivores reviennent à un rayon de 1,00.

![Carnivores, lignée](preuves-etape-5c/lignee/population-carnivores.svg)
![Rayon, lignée](preuves-etape-5c/lignee/rayon.svg)
![Part des tuées qui étaient juvéniles, lignée](preuves-etape-5c/lignee/tuees-juveniles.svg)

### 3.12 Reconnaître les siens, prolongé à 40 h

Décidé par le porteur du projet le 10 décembre 2026 au soir, après le §3.11 : savoir si les 3 répliques qui avaient encore des carnivores à 20 h les gardent. Même monde (`config/climat-lignee.toml`), même protocole, seule la durée change : 40 h. L'atelier fait toujours les graines 1 à N, donc les 8 répliques sont refaites ; leurs 20 premières heures sont identiques octet par octet au §3.11 (les 8 `stats.csv`). Calcul : 1 h 56. Courbes et bilan : `docs/preuves-etape-5c/lignee-40h`.

```
genofauna-lab evoluer --config config/climat-lignee.toml --duree 144000 --repliques 8 --population-depart genomes/proies-5a.json:95 --population-depart genomes/predateur-amorce.json:5 --sortie target/climat-lignee-40h
```

| Réplique | Carnivores de 20 h à 26 h (relevés toutes les 2 h) | Extinction des carnivores | Herbivores à 40 h |
| --- | --- | --- | --- |
| 1 | 27, 29, 34, 23 | **26 h 40** | 432 |
| 2 | 31, 38, 25, 28 | **26 h 37** | 268 |
| 7 | 68, 80, 39, 49 (et 52 à 28 h) | **29 h 04** | 420 |
| Les 5 autres | déjà éteints (§3.11) | — | 405 à 777 |

- **Critère, coexistence à 40 h : 0 réplique sur 8.** L'équilibre du §3.11 n'était pas durable : il a tenu de 18 à 21 h après le plancher, puis s'est rompu.
- **La chute est brutale** : après 6 à 9 h d'oscillations normales, les carnivores passent d'environ 30 à 0 en une demi-heure (réplique 2 : 24 à 26 h 07, 9 à 26 h 22, 1 à 26 h 37).
- **Ils meurent de faim** (90 % des morts des 30 dernières minutes), avec des proies en vue (médiane 3 au moment de la mort). Les tueurs restants sont des herbivores à mâchoire, jamais leur lignée.
- **Leur nourriture est rare** : de petits carnivores (rayon 1,0) ne mordent que les juvéniles des herbivores (au plus 0,8), et il n'y en a que 12 à 28 à la fois parmi 150 à 250 herbivores. Le rayon des carnivores et celui des herbivores ne bougent pas avant la chute : rien ne change dans les corps, c'est une baisse de nourriture qui, sur une population de quelques dizaines, ne se rattrape pas.
- **Ce que cela veut dire** : « reconnaître les siens » donne la meilleure survie de la 5c dans le monde de 100 × 100 (médiane ~7 h, jusqu'à 21 h après le plancher), mais pas une coexistence. Le problème qui reste est celui du §3.7 : une population de quelques dizaines de carnivores finit par s'éteindre au hasard d'un creux.

![Carnivores, lignée, 40 h](preuves-etape-5c/lignee-40h/population-carnivores.svg)
![Herbivores, lignée, 40 h](preuves-etape-5c/lignee-40h/population-herbivores.svg)

### 3.13 Grand monde + reconnaître les siens (40 h)

Suite du choix 2 (11 décembre 2026, après le §3.12) : tester si le grand monde de 200 × 200 (`config/climat-grand-lignee.toml`, même densité que `climat-lignee.toml`, 4 fois les populations initiales et le plafond de 4 000) permet aux petits carnivores de passer les creux sans s'éteindre sur 40 h. Calcul : 12 h 05. Courbes et bilan : `docs/preuves-etape-5c/grand-lignee`.

```
genofauna-lab evoluer --config config/climat-grand-lignee.toml --duree 144000 --repliques 8 --population-depart genomes/proies-5a.json:380 --population-depart genomes/predateur-amorce.json:20 --sortie target/climat-grand-lignee
```

| Réplique | Carnivores au maximum | Réensemencés (8 h) | Morts tuées | Population finale (H/O/C) | Carnivores seuls après 8 h | Rayon des carnivores à 8 h (min → fin) |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 353 | 2 494 | 133 685 | 3 362 / 0 / 0 | 15 min (ext. 8 h 14) | 1,47 (1,35 → —) |
| 2 | 354 | 2 368 | 148 872 | 3 361 / 0 / 0 | 4 min (ext. 8 h 03) | 1,49 (1,32 → —) |
| 3 | 416 | 3 | 879 506 | 837 / 0 / **177** | **vivants à 40 h** | 1,38 (1,00 → 1,00) |
| 4 | 358 | 353 | 168 149 | 2 810 / 0 / 0 | 15 min (ext. 8 h 14) | 1,36 (1,00 → —) |
| 5 | 311 | 1 663 | 136 198 | 3 352 / 0 / 0 | 4 min (ext. 8 h 03) | 1,46 (1,12 → —) |
| 6 | 499 | 3 | 920 380 | 759 / 0 / **148** | **vivants à 40 h** | 1,24 (1,00 → 1,02) |
| 7 | 316 | 1 064 | 258 825 | 2 828 / 0 / 0 | 384 min (ext. 14 h 23) | 1,48 (1,00 → —) |
| 8 | 476 | 280 | 332 505 | 3 414 / 0 / 0 | **620 min** (ext. 18 h 19) | 1,00 (1,00 → —) |

| Mesure | Lignée 100 × 100, 40 h (§3.12) | Grand monde + lignée, 40 h (§3.13) |
| --- | --- | --- |
| Répliques avec des carnivores à 20 h | 3 / 8 | 2 / 8 |
| Répliques avec des carnivores à 40 h | 0 / 8 | **2 / 8** (répliques 3 et 6) |
| Carnivores dans les répliques qui tiennent (après 8 h) | ~25 à 80 (extinction 26 h 37 – 29 h 04) | **moyenne 186** (creux min 38 et 56, pics 416 et 447) |
| Juvéniles herbivores disponibles (après 8 h) | 12 à 28 | **moyenne 65 à 68** (min 27 et 34) |
| Carnivores tués par leur propre lignée (après 8 h) | 0 % | 0 % |
| Carnivores tués (et non morts de faim), après 8 h | 9 % | 13 % (99 % des jeunes tués par des herbivores adultes) |
| Part de l'énergie carnivores dans le cerveau (après 8 h) | 12 % | **16 %** (3 % pendant le plancher) |

- **Critère, coexistence à 40 h : 2 répliques sur 8.** Le critère de 6 répliques sur 8 n'est pas atteint, mais c'est **la première fois** que des carnivores tiennent **40 h complètes** (32 h autonomes après la fin du plancher à 8 h) avec des effectifs élevés : **177** (réplique 3) et **148** (réplique 6) à 40 h.
- **L'hypothèse du grand monde se vérifie dans les répliques qui s'installent.** Dans les répliques 3 et 6, les carnivores n'ont eu besoin que de 3 réensemencements pendant les 8 premières heures ; après 8 h, ils se stabilisent au rayon minimal (~1,00–1,02) et oscillent sans jamais menacer de s'éteindre : moyenne 186 carnivores (creux minimal 38 en réplique 3 et 56 en réplique 6), face à ~670–705 herbivores et ~65–68 juvéniles herbivores en permanence. Les trois bandes (nord, milieu, sud) sont peuplées à 40 h (réplique 3 : 26 / 63 / 88 carnivores ; réplique 6 : 15 / 41 / 92).
- **Complexité cérébrale en hausse continue.** Dans les répliques 3 et 6, les câbles actifs moyens passent de 11,5 au départ à **48,6** (réplique 3) et **52,7** (réplique 6) à 40 h (neurones cachés : 6,7 et 9,2), et la dépense cérébrale atteint 16 % du budget énergétique des carnivores après 8 h. À l'inverse, dès que les carnivores disparaissent (ex. réplique 8 après 18 h), les câbles retombent vers ~10,5.
- **Pourquoi 6 répliques sur 8 échouent encore.** Le goulot d'étranglement s'est déplacé vers la **phase d'établissement** : dans 4 répliques (1, 2, 4, 5), les carnivores ne parviennent pas à prendre pied pendant les 8 h du plancher (353 à 2 494 réensemencements, rayon encore entre 1,36 et 1,49 à 8 h) et disparaissent en 4 à 15 min après 8 h. La réplique 7 rapetisse tardivement et s'éteint à 14 h 23 ; la réplique 8 atteint le rayon 1,00 dès 8 h (183 carnivores) et tient 10 h 20 avant de décliner puis s'éteindre à 18 h 19.
- **Ce que cela veut dire :** la taille du monde (200 × 200) suffit bien à rendre durable sur 40 h la niche « petit prédateur de petits » une fois établie, mais la transition depuis le prédateur-amorce reste aléatoire (2/8 répliques).

![Carnivores, grand monde + lignée, 40 h](preuves-etape-5c/grand-lignee/population-carnivores.svg)
![Herbivores, grand monde + lignée, 40 h](preuves-etape-5c/grand-lignee/population-herbivores.svg)
![Câbles actifs, grand monde + lignée, 40 h](preuves-etape-5c/grand-lignee/cables.svg)

### 3.14 Coexistence 8/8 sur 40 h — écosystème équilibré (clôture de la 5c)

Aboutissement des essais des 12 et 13 décembre 2026 (`config/climat-grand-equilibre.toml`, voir `docs/DECISIONS.md` pour le détail des essais intermédiaires : `predateur-5c`, `lignee_partagee_depart`, vieillissement v1/v2, et `cout_froid_nord`). L'écosystème combine six règles naturelles (toutes inactives par défaut, empreintes antérieures inchangées) :

- **Lignée même classe + lignée partagée au départ** (`epargner_sa_lignee_meme_classe = true`, `lignee_partagee_depart = true`) : supprime la guerre entre lignées au démarrage et ferme la faille d'immunité des descendants redevenus herbivores.
- **Vieillissement progressif selon la taille** (`debut = 180 s` à rayon 1,0 ; `405 s` à rayon 1,5 ; métabolisme croissant et perte de force jusqu'à 30 %) : renouvelle continuellement les herbivores.
- **Croissance à coût proportionnel** (`croissance.cout_proportionnel = true`) : un juvénile paie de 50 % à 100 % des dépenses adultes pendant ses 30 s de croissance.
- **Carcasses en viande pure + pourrissement sur 90 s + spécialisation digestive** (`carcasse_viande_pure = true`, `duree_carcasse = 90.0`, `specialisation_digestive = true`) : supprime l'envahissement par les omnivores et renvoie l'énergie des carcasses non mangées au réservoir.
- **Mutations de câbles équilibrées** (`proba_ajouter_cable = 0.05`, `proba_desactiver_cable = 0.05`, `proba_inserer_neurone = 0.01`) : stoppe le gonflement mécanique des cerveaux qui étouffait les carnivores au-delà de 25 h.

Calcul : 3 h 55 (avec le moteur optimisé ×4,02, `--fenetres non`). Courbes et bilan : `docs/preuves-etape-5c/grand-equilibre`.

```
genofauna-lab evoluer --config config/climat-grand-equilibre.toml --duree 144000 --repliques 8 --fenetres non --population-depart genomes/proies-5a.json:380 --population-depart genomes/predateur-amorce.json:20 --sortie target/climat-grand-equilibre
```

| Réplique | Carnivores max | Réens. (8 h) | Moy. carn. après 8 h (min – max) | Population à 40 h (H / O / C) | Rayon carn. (40 h) | Câbles / neurones (40 h) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 573 | **0** | 268 (42 – 501) | 402 / 0 / **273** | 1,00 | 16,4 / 8,6 |
| 2 | 479 | **0** | 237 (12 – 468) | 657 / 0 / **88** | 1,00 | 24,2 / 11,5 |
| 3 | 475 | **0** | 241 (63 – 472) | 374 / 0 / **321** | 1,06 | 15,7 / 7,5 |
| 4 | 505 | **0** | 294 (124 – 505) | 538 / 0 / **199** | 1,27 | 23,6 / 12,5 |
| 5 | 497 | **0** | 268 (58 – 472) | 474 / 0 / **278** | 1,16 | 22,2 / 8,7 |
| 6 | 525 | **0** | 209 (8 – 448) | 637 / 0 / **102** | 1,00 | 18,7 / 6,7 |
| 7 | 613 | **0** | 194 (38 – 431) | 582 / 0 / **131** | 1,01 | 20,5 / 7,5 |
| 8 | 574 | **0** | 276 (57 – 574) | 495 / 0 / **228** | 1,26 | 18,5 / 10,4 |

- **Critère, coexistence : 8 répliques sur 8 à 20 h et 8 répliques sur 8 à 40 h** (32 h autonomes sans aucune aide ; seuil demandé : 6/8 à 20 h). **Étape 5 (Jalon 1) officiellement validée.**
- **Aucune béquille nécessaire :** **0 réensemencement carnivore** sur les 8 répliques, même pendant les 8 premières heures ; **0 omnivore** à 40 h (deux espèces pures et stables, 1 620 carnivores vivants au total à 40 h).
- **Force de rappel démontrée :** même lorsqu'une réplique descend bas (`R6` à 8 carnivores, `R2` à 12), elle rebondit durablement (102 et 88 à 40 h).
- **Cerveaux sobres et efficaces :** après ~1 500 générations, les cerveaux restent stabilisés entre 15,7 et 24,2 câbles actifs (4 % seulement des dépenses carnivores après 8 h, dépenses totales 1,06 /s pour 1,48 /s de gains, 43 % donné aux petits, 0 % de cannibalisme).
- **Spécialisation nord/sud (essai `climat-grand-froid`, 80 h) :** dans un monde d'un seul tenant, même avec `cout_froid_nord = 0.8`, le brassage depuis le sud (4× plus peuplé) efface l'écart de taille nord/sud (`1,00–1,01` partout). La différenciation régionale sera traitée par séparation géographique à l'**Étape 6 (Continent `2 × 2` & migrations)**.

![Carnivores, écosystème équilibré, 40 h](preuves-etape-5c/grand-equilibre/population-carnivores.svg)
![Herbivores, écosystème équilibré, 40 h](preuves-etape-5c/grand-equilibre/population-herbivores.svg)
![Câbles actifs, écosystème équilibré, 40 h](preuves-etape-5c/grand-equilibre/cables.svg)

## 4. Hypothèses et choix soumis au porteur du projet

Hypothèses :

1. **Un refuge pour les proies ne sauve pas les prédateurs.** Les proies survivent déjà ; ce qui manque, c'est un moyen pour les prédateurs de passer les creux. Le gradient aide un peu, parce que les proies du sud, mieux nourries, se reconstituent plus vite, mais pas assez.
2. **Une différence de quantité de nourriture ne crée pas de spécialisation** : les créatures se répartissent selon la nourriture, et chacune en reçoit autant au nord qu'au sud. Il faudrait un compromis (un trait utile au nord et nuisible au sud), comme le coût du froid.

Choix (étape 5c close au §3.14 avec **8/8 répliques en coexistence sur 40 h** et 0 réensemencement ; X fait §3.3 ; Z fait §3.4 ; diagnostic §3.5 ; R1 §3.6 ; P §3.7 ; morsure §3.8 ; C §3.9 ; tueur §3.10 ; lignée §3.11–§3.12 ; grand monde + lignée §3.13 ; Y coût du froid testé sur 80 h sans écart nord/sud à cause du brassage → suite en îlots à l'étape 6) :

- **X. Gradient dans le grand monde** (fait, §3.3 : pas de coexistence) (200 × 200, même densité, comme le choix W de la 5b) : aucune ligne de code, seulement une configuration ; environ 1 h 30 de calcul. Les deux effets qui ont allongé la survie des prédateurs (grand monde : médiane 1 h 15 ; gradient : × 3) se cumulent peut-être. Recommandé comme étape suivante, la moins chère.
- **Y. Coût du froid** (règle de Bergmann) : les petits corps paient plus au nord. Vise surtout la spécialisation ; nouvelle règle du monde.
- **Z. Obstacles** (fait, §3.4, sous forme de fourrés : pas de coexistence) (Huffaker) : passages étroits pour les proies. Plus de code (collisions avec des murs intérieurs, vue masquée), et, d'après l'hypothèse 1, un refuge pour les proies risque de ne pas suffire.
- **C. Croissance des petits** (fait, §3.9 : pas de coexistence, survie médiane ~50 min) : chaque petit naît à une fraction de sa taille adulte et grandit ; les proies peuvent toujours devenir grosses, mais leurs petits restent à portée des prédateurs. Nouvelle règle du monde.
- **Q. Plancher permanent de prédateurs** : garder quelques carnivores réensemencés depuis l'archive des prédateurs évolués, sans limite de temps. Pragmatique pour un jeu, mais cela change le critère de coexistence.

## 5. Commits et documents

| Commit | Contenu |
| --- | --- |
| `2398652` | Gradient nord-sud dans le cœur, tests, `SPEC.md`, `GLOSSAIRE.md`, `DECISIONS.md`, `Etape-5c.md` |
| `9309cc1` | Mesures par bande (`stats.csv`, courbes), `config/climat.toml`, `README.md` |
| `1cecaac` | Démo des deux protocoles, courbes, ce rapport |
| `011357e` | Choix X : `config/climat-grand.toml`, démo, courbes (`docs/preuves-etape-5c/grand`), §3.3 |
| `f6c8798` | Fourrés dans le cœur (choix Z), `Etape-5c-refuges.md`, tests, `SPEC.md`, `GLOSSAIRE.md` |
| `a6f84b0` | Colonnes des fourrés, `config/climat-refuges.toml`, `gf_obstacles_depuis_config`, murs dans la visionneuse |
| `33166e9` | Choix Z : démo, courbes (`docs/preuves-etape-5c/refuges`), §3.4 |
| `ef4ddcb` | Bilan d'énergie des créatures dans le cœur, `Etape-5c-diagnostic.md` |
| `87d73ef` | `bilans-carnivores.csv`, `scripts/bilan-predateurs.py`, démo du diagnostic, §3.5 |
| `013c5ef` | Réglage R1 : `reserve_apres_naissance`, `config/climat-reserve.toml` |
| `1f38270` | Démo de R1, bilans et courbes (`docs/preuves-etape-5c/reserve`), §3.6 |
| `fd2f5b9` | Choix P : `config/climat-abondance-x2.toml`, `config/climat-abondance-x3.toml`, démos, bilans et courbes (`docs/preuves-etape-5c/abondance-x2`, `abondance-x3`), §3.7 |
| `a1ca28d` | Essai de la morsure élargie : `config/climat-abondance-x2-morsure.toml`, bilans et courbes (`docs/preuves-etape-5c/morsure`), §3.8 ; cadrage `docs/Etape-5c-croissance.md` |
| `97e76dd` | Croissance des petits dans le cœur (choix C), tests, `SPEC.md`, `GLOSSAIRE.md` |
| `ef3266f` | Rejeu version 4 (rayon actuel), colonnes et courbes des juvéniles, `config/climat-croissance.toml`, visionneuse et tests Unity |
| `749fd18` | Choix C : démo, bilans et courbes (`docs/preuves-etape-5c/croissance`), §3.9 |
| `45b2ce5` | Mesure du tueur dans les relevés, colonnes de `bilans-carnivores.csv`, `bilan-predateurs.py` |
| `a170e5b` | Qui tue les jeunes carnivores : démo du §3.9 rejouée, bilan, §3.10 |
| `70cc26f` | Reconnaître les siens dans le cœur (`epargner_sa_lignee`), colonne `tueur_meme_lignee`, cadrage `docs/Etape-5c-reconnaitre-les-siens.md` |
| `a6aa076` | Reconnaître les siens : `config/climat-lignee.toml`, §3.9 rejoué avec la mesure, démo, bilans et courbes (`docs/preuves-etape-5c/lignee`), §3.11 |
| `ade4c70` | Reconnaître les siens prolongé à 40 h : bilan et courbes (`docs/preuves-etape-5c/lignee-40h`), §3.12 |
| `2ba4cf6` | Grand monde + reconnaître les siens (40 h) : `config/climat-grand-lignee.toml`, bilan et courbes (`docs/preuves-etape-5c/grand-lignee`), §3.13 |
| `7ada0ea` | Lignée même classe, vieillissement selon la taille, coût juvénile proportionnel, carcasses viande pure et spécialisation digestive |
| `7cc8dff` | Pourrissement des carcasses (`predation.duree_carcasse`) |
| `8582442` | Optimisation perception/grille et profil release (×4,02, bit-à-bit identique) |
| `7bc7737` | Choix Y : coût du froid au nord (`cout_froid_nord`, `config/climat-grand-froid.toml`) |
| ce commit | Clôture de l'étape 5c (8/8 sur 40 h) : bilan et courbes (`docs/preuves-etape-5c/grand-equilibre`), §3.14, `ROADMAP.md` mis à jour |
