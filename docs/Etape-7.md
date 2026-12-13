# Genofauna — Étape 7 : Vie intérieure & apprentissage

Version : 13 décembre 2026
Prérequis : étape 6 close (`docs/PREUVES-ETAPE-6.md` : continent `2 × 2` stable 4/4 sur 20 h, 4 biomes différenciés, ×70 temps réel).

## 1. Objectif et découpage

Passer de créatures purement réflexes (même stimulus → toujours même mouvement) à des créatures dotées d'une **vie intérieure** et capables de **s'adapter pendant leur vie**.

L'étape est découpée en **deux sous-étapes mesurées séparément** :
- **Étape 7a — Vie intérieure (états internes)** : ajout de 3 capteurs internes (`faim`, `peur`, `fatigue`) + effet physique de la fatigue (essoufflement musculaire). Vérification que l'évolution câble réellement ces entrées et fait émerger des modulations comportementales.
- **Étape 7b — Apprentissage pendant la vie (plasticité)** : plasticité hebbienne neuromodulée (pilotée par les signaux de récompense/douleur de 7a) face à des **variations rapides (1 à 3 min)** et aux **chocs de migration** dans le continent `2 × 2`, avec **test d'ablation** (avec vs sans plasticité).

---

## 2. Spécification de l'étape 7a — États internes

Nouvelle section optionnelle `[vie_interieure]` dans `ConfigMonde` (`actif = false` par défaut → **empreintes des étapes 1 à 6 strictement inchangées**).

### 2.1 Les 3 états internes (valeurs dans `[0 ; 1]`)

1. **Faim** (`EtatInterne::Faim`)
   - Formule : `faim = (1 − energie / energie_max)` borné dans `[0 ; 1]`.
   - `0` = ventre plein ; `1` = affamée.
   - Utile à toutes les classes (économiser son énergie rassasiée, prendre plus de risques affamée).

2. **Peur / Stress** (`EtatInterne::Peur`)
   - Décroissance douce (mémoire émotionnelle courte) : à chaque pas, `peur ← peur × exp(−dt / duree_peur)` (`duree_peur = 6,0 s` par défaut, demi-vie ≈ 4,2 s).
   - Montée par perception : si un œil voit un individu capable de mordre cette créature (canal `Danger`, intensité `d`), `peur ← max(peur, d)`.
   - Montée par douleur : si la créature **subit une morsure** (étape 9 bis), `peur ← 1,0` immédiatement.
   - Règle universelle : s'applique aux proies comme aux jeunes/petits prédateurs face à un prédateur plus gros d'une autre lignée ; un gros prédateur adulte au sommet reste naturellement à `0`.

3. **Fatigue musculaire** (`EtatInterne::Fatigue`)
   - Calculée à partir de l'effort moteur moyen du pas : `effort = (commande_gauche + commande_droite) / 2` dans `[0 ; 1]`.
   - Seuil de croisière `seuil_effort = 0,5` :
     - **Sprint (`effort > 0,5`)** : la fatigue monte à raison de `((effort − 0,5) / 0,5) × (dt / duree_sprint)` (`duree_sprint = 12,0 s` par défaut : 12 s de sprint à fond de 0 à 1).
     - **Croisière calme / repos (`effort ≤ 0,5`)** : la fatigue redescend à raison de `((0,5 − effort) / 0,5) × (dt / duree_repos)` (`duree_repos = 8,0 s` par défaut : 8 s à l'arrêt pour récupérer de 1 à 0).
   - **Effet physique (essoufflement)** : la poussée effective des déplaceurs est multipliée par `1 − penalite_fatigue × fatigue` (`penalite_fatigue = 0,30` par défaut, soit jusqu'à **−30 % de poussée** à fatigue `1`).
   - **Conservation de l'énergie** : strictement préservée (les dépenses suivent la poussée réelle).
   - **Comportement attendu** : alternance patrouille calme (`effort ≤ 0,5`, récupération) et sprint au moment décisif pour fuir ou capturer une proie.

### 2.2 Intégration dans le génome, le cerveau et l'export

- `RefNeurone` gagne `Interne { etat: EtatInterne }` (`faim`, `peur`, `fatigue`).
- Rétrocompatibilité complète : les génomes existants (`proies-5a.json`, `predateur-amorce.json`) restent valides tels quels et se câblent sur les états internes par mutation dès le démarrage de l'évolution.
- Numérotation des entrées dans `Cerveau` (quand `vie_interieure.actif = true`) : les 3 entrées internes sont ajoutées immédiatement après les entrées des yeux (`nb_yeux × nb_canaux + 0..3`).
- Le masque `Cerveau::masque_entrees_lues` reste actif : si `Peur` est câblée par le cerveau mais pas le canal `Danger` direct, la perception calcule néanmoins le max de `Danger` pour alimenter la peur ; si ni `Danger` ni `Peur` ne sont lus, le calcul reste sauté.
- Export autonome (`CreatureExportee`) : le champ `etats_internes: Option<Vec<f32>>` (déjà réservé à l'étape 6) transporte `[faim, peur, fatigue]` lors des migrations entre îlots et des exports/imports manuels.

### 2.3 Mesures et critères de validation de 7a

- Tests unitaires dans `genofauna-core` :
  - montée/descente exacte de `faim`, `peur` (vue danger + morsure + décroissance) et `fatigue` (sprint, récupération, réduction de poussée) ;
  - conservation exacte de l'énergie et déterminisme strict avec `vie_interieure.actif = true` ;
  - préservation de `[faim, peur, fatigue]` dans `CreatureExportee` lors d'une migration ;
  - empreintes historiques des étapes 1–6 strictement inchangées quand `vie_interieure.actif = false`.
- Nouvelles colonnes de mesure (dans `stats.csv` d'îlot / évolution) :
  - `%` de créatures ayant au moins 1 câble actif depuis `faim`, `peur` et `fatigue` ;
  - valeurs moyennes de `faim`, `peur`, `fatigue` et de l'effort moteur (`effort_moyen`).
- **Preuve d'ablation 7a** : comparaison sur le continent `2 × 2` (`20 h`, ~18–20 min de calcul grâce à l'optimisation ×2,23) **avec** vs **sans** vie intérieure, + vérification qu'une fraction significative des créatures câble et exploite `faim`, `peur` et `fatigue` pour moduler son allure.

### 2.4 Résultats validés de l'étape 7a (run d'ablation 20 h, `target/archipel-2x2-7a-20h`)

Comparaison directe contre le témoin étape 6 (`target/archipel-2x2-20h-v2`, mêmes 4 biomes, mêmes graines, 26 min 34 s de calcul, empreinte `d5963b649b6604c6`) :
- **+10 % de population vivante** en moyenne sur 16 h – 20 h dans les **4 biomes sans exception** (`savane` `414 → 465`, `foret` `416 → 465`, `polaire` `366 → 395`, `aride` `274 → 282`, 0 omnivore, énergie globale exacte `1 080 000,0`).
- **Câblage massif des 3 états internes** (de `0 %` au départ à `56,8 %` faim, `49,5 %` peur, `81,0 %` fatigue en moyenne à 20 h) avec stratégies émergentes distinctes :
  - **Fatigue (frein universel)** : jusqu'à `99,3 %` des herbivores (`foret`/`polaire`) et `91,8 %` des carnivores (`aride`), poids moteurs massivement négatifs (`−0,66` à `−2,68`), effort moyen calé à `0,47` juste sous le seuil de sprint (`0,50`).
  - **Peur (« fuite » vs « immobilisation » selon le biome)** : en `savane` ouverte, `71,2 %` des herbivores câblent `peur` en **positif (`+0,69`)** (sprint de fuite) ; en `foret` à fourrés, `72,1 %` la câblent en **négatif (`−0,33`)** (ralentissement / immobilisation) ; `0,0 %` chez les carnivores au sommet du `polaire`.
  - **Faim** : accélération chez les proies affamées (`savane` `+0,27`, `polaire` `+0,49`) ; économie à l'affût chez les prédateurs (`savane` `−1,12`, `polaire` `−1,26`).

---

## 3. Étape 7b — Mémoire récurrente multi-échelles (CTRNN) & adaptation en contexte

Arbitrage technique du 13 décembre 2026 : plutôt qu'une plasticité hebbienne synaptique instantanée (sensible au problème de récompense retardée et coûteuse à sérialiser), l'étape 7b s'appuie sur des **réseaux récurrents à temps continu (CTRNN)** :

- **Neurones cachés à constante de temps `τ_i` évolutive** : chaque neurone caché porte une constante de temps `τ_i` évoluée sur échelle logarithmique (de **`0,05 s`** pour les réflexes rapides jusqu'à **`120 s`** pour une mémoire de territoire, de poursuite ou de saison) et un état interne continu `h_i(t)` mis à jour par intégration exponentielle inconditionnellement stable :
  `h_i(t + dt) = (1 − α_i) · h_i(t) + α_i · tanh(biais_i + Σ w_ij · val_j(t))`, avec `α_i = 1 − exp(−dt / τ_i)` précalculé à la naissance.
- **Connexions récurrentes autorisées** entre neurones cachés (y compris auto-boucles), activées par une option de configuration (`[vie_interieure]` / `memoire_recurrente = false` par défaut → empreintes des étapes 1 à 7a inchangées).
- **Sérialisation légère** : `CreatureExportee` transporte simplement le petit vecteur d'états cachés `etats_caches: Option<Vec<f32>>` (1 à 6 flottants) lors des migrations entre îlots et des exports/imports manuels.
- **Terrain d'adaptation (anti effet Baldwin)** :
  1. **Variations locales rapides (1 à 3 min)** dans chaque îlot (ex. déplacement cyclique de la zone fertile / saisons rapides) afin que chaque individu profite de son adaptation en contexte pendant sa vie ;
  2. **Choc post-migration** dans le continent `2 × 2` comme test grandeur nature d'adaptation à un biome inconnu.
- **Test d'ablation honnête** : comparaison stricte **7a seul vs 7a + 7b (CTRNN)** sur mêmes graines (survie, modulation, adaptation aux variations rapides et taux de colonisation des migrants).

### 3.1 Résultats validés de l'étape 7b (Plan A : 40 h graines `1–4` + 30 h graines neuves `101–104`)

Voir le dossier complet [`docs/PREUVES-ETAPE-7.md`](PREUVES-ETAPE-7.md) :
- **Stabilité 4/4 îlots** et **conservation exacte de l'énergie (`1 080 000,0`)** sur les 4 runs (`0` omnivore, jusqu'à `1 198` générations).
- **Vague 1 (`40 h`)** : après une phase d'exploration (`0–12 h`) et un pic proies (`16–20 h`, `+17,9 %` biomasse), les carnivores adoptent le CTRNN à leur tour (`87–100 %` à `40 h`), stabilisant l'écosystème à `+1,8 %` d'énergie active, `-4,6 %` d'effectifs et `-11 %` de câbles actifs, avec spécialisation nette des constantes de temps (`τ` médian `2,01 s` et `23,8 %` lents `≥ 15 s` chez les herbivores vs `0,62 s` chez les carnivores).
- **Vague 2 (`30 h`, graines neuves `101–104`)** : parité confirmée en `savane` et `foret`, mais identification d'un gonflement récurrent en `aride` (`23,1` câbles actifs vs `12,8` en `7a`), à corriger en freinant l'ajout de câbles `cache → cache` et en adoucissant leurs poids initiaux (run de contrôle planifié en soirée).

---

## 4. Horizon ultérieur — Diversité alimentaire & micro-mémoire associative (DeltaNet)

Point acté le 13 décembre 2026 pour la planète jouable finale :
- **Diversité de nourriture / ressources** : à terme, les biomes devront proposer plusieurs types de ressources (plantes, baies, nutriments saisonniers, voire espèces toxiques selon le biome) plutôt qu'un unique type de granule uniforme.
- **Micro-mémoire associative à règle Delta (`M_t`)** : dès que les créatures devront distinguer plusieurs signatures sensorielles distinctes (aliments nourrissants vs toxiques dans un nouvel îlot, ou reconnaissance individuelle des humains à l'étape 10), on pourra coupler le CTRNN moteur à une **micro-matrice associative** (`8 × 8`, mise à jour par règle Delta `v_t − M k_t` déclenchée uniquement sur événements saillants : repas, intoxication, morsure) pour obtenir un véritable apprentissage *one-shot* en cours de vie sans alourdir la sérialisation ni le budget CPU.
