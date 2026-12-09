# Genofauna — Preuves de l'étape 5c (Climat et refuges), premier passage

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

## 4. Hypothèses et choix soumis au porteur du projet

Hypothèses :

1. **Un refuge pour les proies ne sauve pas les prédateurs.** Les proies survivent déjà ; ce qui manque, c'est un moyen pour les prédateurs de passer les creux. Le gradient aide un peu, parce que les proies du sud, mieux nourries, se reconstituent plus vite, mais pas assez.
2. **Une différence de quantité de nourriture ne crée pas de spécialisation** : les créatures se répartissent selon la nourriture, et chacune en reçoit autant au nord qu'au sud. Il faudrait un compromis (un trait utile au nord et nuisible au sud), comme le coût du froid.

Choix, à décider :

- **X. Gradient dans le grand monde** (200 × 200, même densité, comme le choix W de la 5b) : aucune ligne de code, seulement une configuration ; environ 1 h 30 de calcul. Les deux effets qui ont allongé la survie des prédateurs (grand monde : médiane 1 h 15 ; gradient : × 3) se cumulent peut-être. Recommandé comme étape suivante, la moins chère.
- **Y. Coût du froid** (règle de Bergmann) : les petits corps paient plus au nord. Vise surtout la spécialisation ; nouvelle règle du monde.
- **Z. Obstacles** (Huffaker) : passages étroits pour les proies. Plus de code (collisions avec des murs intérieurs, vue masquée), et, d'après l'hypothèse 1, un refuge pour les proies risque de ne pas suffire.
- **Q. Plancher permanent de prédateurs** : garder quelques carnivores réensemencés depuis l'archive des prédateurs évolués, sans limite de temps. Pragmatique pour un jeu, mais cela change le critère de coexistence.

## 5. Commits et documents

| Commit | Contenu |
| --- | --- |
| `2398652` | Gradient nord-sud dans le cœur, tests, `SPEC.md`, `GLOSSAIRE.md`, `DECISIONS.md`, `Etape-5c.md` |
| `9309cc1` | Mesures par bande (`stats.csv`, courbes), `config/climat.toml`, `README.md` |
| ce commit | Démo des deux protocoles, courbes, ce rapport |
