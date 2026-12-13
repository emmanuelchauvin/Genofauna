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

---

## 3. Aperçu de l'étape 7b — Apprentissage pendant la vie (à affiner après 7a)

Une fois 7a validée, 7b s'appuiera directement sur ses signaux internes :
- **Plasticité hebbienne neuromodulée (3 facteurs)** : chaque câble porte un paramètre évolutif `plasticite` (`η`, 0 par défaut), modulé par la **récompense** (baisse de faim après un repas) et la **douleur / stress** (hausse brutale de peur / morsure), avec rappel doux vers le poids inné et bornage pour éviter toute divergence.
- **Terrain d'apprentissage (anti effet Baldwin)** :
  1. **Variations locales rapides (1 à 3 min)** dans chaque îlot (zone fertile mobile / saisons rapides) afin que *chaque* individu tire profit de l'apprentissage au cours de sa vie ;
  2. **Choc post-migration** dans le continent `2 × 2` comme test grandeur nature d'adaptation à un biome inconnu.
- **Test d'ablation honnête** : comparaison stricte **avec vs sans plasticité** (survie, taux de colonisation des migrants, persistance des taux de plasticité non nuls après 20 h). Si les chiffres montrent que l'hebbien neuromodulé apporte peu dans nos mondes, on évaluera l'ajout de **neurones récurrents (mémoire courte)**.
