# Genofauna — Substrat évolutif V2 (Conception)

*Statut : document de conception stratégique (27 décembre 2026) — à engager après la validation des Paliers 2 et 3 de l'Étape 17.*  
*Contexte : bilan empirique des Étapes 14 à 17c (Méga-Runs GCP `640,7 h` et `1 044 h`, déverrouillage stéréo `14e`/`17b-stereo`/`17c-stereo`) et réflexion sur le substrat minimal d'évolution cognitive ouverte.*

---

## 1. Constat et problème fondamental

Jusqu'à l'Étape 17, Genofauna a progressé par **briques spécialisées opt-in**, une par palier cognitif :

- **Palier 1 (`culture.rs`)** : canaux vocaux fixes `SignalA`/`SignalB` et oreilles dédiées `EcouteA`/`EcouteB`.
- **Palier 2 (`memoire_sociale.rs`)** : table associative de 16 individus maintenue **par le moteur Rust**, exposant `ReputationGauche`/`ReputationDroite`.
- **Palier 3 (`outils.rs`)** : deux types d'entités ad hoc (`ObjetOutil` pierre et `CoqueDure` fruit blindé) reliés par une règle codée en dur (`pierre + coque → 3 granules`), avec leurs entrées/sorties dédiées (`OutilG/D`, `CoqueG/D`, `PorteOutil`, `ActionOutil`).

Cette approche incrémentale a permis de livrer rapidement des preuves scientifiques solides, reproductibles et sans aucune régression. Cependant, l'expérience empirique (notamment le Méga-Run `mega17c` de `1 044` heures-îlots du 26 décembre 2026) met en évidence **trois plafonds structurels** qui empêchent d'aller au-delà des Paliers 3–4, même avec une puissance de calcul illimitée :

1. **Plafond cognitif (`cerveau.rs`)** :
   - Plasticité synaptique uniforme : un seul gène `plasticite_hebb` et un seul neuromodulateur global (énergie/douleur) gouvernent toutes les synapses sur l'instant $t$, sans lien temporel différé (impossible de relier une action faite 5 secondes plus tôt à une récompense obtenue maintenant) et sans protection des réflexes vitaux contre l'oubli.
   - Encodage direct sujet au *bloat* : au-delà de ~100–200 câbles, la mutation aléatoire dilue les circuits déjà acquis (ex. perte de la directionnalité `dir B` observée sur `mega17c` à `208` câbles).
   - Absence de mémoire associative interne : un CTRNN scalaire pur ne peut pas lier dynamiquement « individu X ↔ valence Y » ou « mot A + mot B » sans une mémoire adressable interne.
2. **Plafond physique (`outils.rs`, `niche.rs`, `obstacles.rs`)** :
   - La physique est **typée par scénario** plutôt que **combinatoire**. Une créature ne peut pas *inventer* d'utiliser une pierre pour bloquer un prédateur dans un passage, consolider un abri, coopérer pour déplacer un objet trop lourd pour elle seule, ou assembler deux objets pour créer un outil composite.
3. **Plafond sensoriel et risque d'overfitting aux benchmarks (`score.rs`)** :
   - Empiler des canaux dédiés par palier fait exploser la taille du vecteur d'entrées et cloisonne chaque concept.
   - Des tests figés risquent de récompenser des réflexes spécialisés (type Braitenberg à 2 états) plutôt qu'une véritable intelligence adaptative.

**Principe directeur du Substrat V2 :** au lieu d'ajouter un nouveau module spécialisé pour chaque palier supérieur, doter le monde d'un **petit ensemble de lois physiques, cognitives et sensorielles universelles et combinatoires** — disponibles dès le départ, soumises à des coûts métaboliques honnêtes — et laisser l'évolution découvrir comment les exploiter.

---

## 2. Invariants non négociables

Tout incrément du Substrat V2 doit respecter strictement les règles fondatrices de Genofauna :

- **Cœur pur (`crates/genofauna-core`)** : aucune entrée-sortie (ni fichier, ni console, ni réseau), aucune nouvelle dépendance non justifiée dans `docs/DECISIONS.md`.
- **Déterminisme bit à bit** : tout tirage passe par `rng` (`ChaCha8Rng`), aucune `HashMap` dans la simulation (`Vec` / `BTreeMap` triés par `Identifiant`), égalité stricte séquentiel vs parallèle (`rayon`).
- **Conservation exacte de l'énergie (`Energie(i64)`)** : zéro énergie créée ou perdue au millième près, y compris pour les objets cassables, les liaisons, le portage et les échanges de la Grille Citoyenne.
- **Isolation opt-in** : toutes les empreintes historiques des étapes 1 à 17 restent strictement inchangées lorsque le mode V2 est inactif.
- **Zéro comportement scripté** : aucun réflexe, aucune recette d'outil, aucune règle sociale câblée à la main.
- **Compatibilité SIMD / cache L1 / futur GPU** : structures plates contiguës, zéro allocation tas sur la boucle chaude de `Monde::pas()`.

---

## 3. Les quatre piliers du Substrat V2

### Pilier 1 — Cerveau V2 : méta-plasticité, mémoire rapide et modularité

#### 1.1 Plasticité locale hétérogène et traces d'éligibilité
Remplacer la règle Oja unique et uniforme par une plasticité paramétrée par connexion (ou par neurone cible pour limiter la taille du génome) :
- **Taux de plasticité individuel** $\eta_i \in [0 ; \eta_{\max}]$ : à $\eta_i = 0$, la synapse est **innée et figée** (protège les réflexes vitaux) ; à $\eta_i > 0$, la synapse est **plastique** (apprentissage au cours de la vie).
- **Règle locale évolutive (type ABCD)** : combinaison pondérée de la corrélation pré×post, de l'activité pré-synaptique, de l'activité post-synaptique et du rappel homéostatique vers le poids inné `poids_initiaux`.
- **Trace d'éligibilité** $e_{ij}(t)$ : mémoire courte par synapse plastique (décroissance exponentielle à constante de temps $\tau_e$ évolutive, de 0,5 s à ~15 s). Lorsqu'un signal de neuromodulation $M(t)$ survient plusieurs secondes après un geste, le poids est mis à jour selon $\Delta w_{ij} \propto \eta_i \cdot M(t) \cdot e_{ij}(t)$.
- **Coût et stockage** : deux tableaux plats parallèles à `Cerveau::liens` (zéro allocation par pas, vectorisable), coût métabolique proportionnel au nombre de synapses réellement plastiques ($\eta_i > 0$).

#### 1.2 Neuromodulation auto-pilotée (multi-canaux internes)
Compléter le signal vital externe (gain d'énergie / douleur de morsure) par **1 à 2 canaux modulateurs internes** produits par des neurones cachés du cerveau lui-même :
- Le cerveau peut ainsi apprendre *quand* graver un souvenir ou renforcer un circuit (ex. à l'apparition d'un événement surprenant, d'un signal vocal d'un congénère, ou d'un objet nouveau), sans attendre une récompense énergétique immédiate.

#### 1.3 Mémoire associative interne (*Fast Weights*)
Offrir au cerveau un petit bloc-notes différentiable interne (sans aucune logique sociale codée en dur) :
- Un tableau fixe contigu par créature de $K = 4$ à $8$ emplacements clé-valeur de dimension $D = 4$ (soit 32 à 64 flottants, intégralement en cache L1, zéro allocation).
- Des neurones dédiés produisent une **clé d'écriture**, une **valeur**, une **porte d'écriture** $\in [0 ; 1]$ et une **clé de lecture** ; la lecture retourne la somme pondérée par similarité (produit scalaire normalisé).
- **Coût métabolique honnête** : proportionnel au gène de capacité active (0 emplacement = coût nul).
- **Test de vérité scientifique** : vérifier que des créatures dotées de *Fast Weights* et de signatures individuelles perceptibles parviennent à réussir l'épreuve du **Palier 2 sans la table codée en dur** de `memoire_sociale.rs`.

#### 1.4 Modularité protégée contre le *bloat*
Pour dépasser les ~64 neurones cachés sans détruire les circuits acquis :
- Structurer les neurones cachés en **modules** (sous-graphes identifiés par un `module_id`).
- Étendre `dupliquer_module` à la duplication d'un sous-circuit cohérent entier (avec ses câbles internes et sa symétrie bilatérale).
- Donner à chaque module un **taux de mutation propre évolutif** : un circuit ancien et critique (locomotion, audition stéréo, fuite) peut abaisser sa mutabilité pour se figer, tandis que les modules récents explorent librement.

---

### Pilier 2 — Physique combinatoire minimale : un seul système d'objets

Unifier progressivement les entités manipulables (`ObjetOutil`, `CoqueDure`, matériaux de `Nid`, obstacles déplaçables) sous une entité physique unique `ObjetPhysique` gérée par une seule `GrillePlate`, décrite par **5 propriétés continues universelles** :

| Propriété | Effet physique neutre | Usages émergents possibles (non scriptés) |
|---|---|---|
| **`masse`** | Inertie, force d'impact, coût énergétique de transport ; au-delà d'un seuil, **impossible à bouger par une seule créature** | Objets lourds imposant la **coopération à 2+** (Palier 4), projectiles, contrepoids |
| **`durete` / `integrite`** | Un choc cinétique d'énergie supérieure à la `durete` réduit l'`integrite` jusqu'à la **fracture** (scission en fragments ou libération du contenu) | Casser une coque avec un objet dur (Palier 3), tailler un objet en éclat plus petit |
| **`encombrement` (solide)** | Bloque réellement les corps physiques (comme un obstacle de fourré) | Barricade contre un prédateur, piège, couloir canalisant des proies |
| **`energie_interne` (`Energie(i64)`)** | Comestible directement seulement si `durete` est basse ; verrouillée sinon jusqu'à fracture (conservation exacte avec le réservoir) | Fruits blindés, réserves durables, troc / don d'objets énergétiques |
| **`liaison` / `isolation`** | Deux objets au contact peuvent être liés (coût énergétique exact, érosion lente retournée au réservoir) ; les objets groupés réduisent localement la perte thermique | Nids / abris construits pièce par pièce, **outils composites** (Palier 7), aménagements durables |

**Trois actions motrices génériques (remplaçant les sorties par palier) :**
1. **`Prehension`** : saisir / lâcher l'objet au contact devant la créature (coût proportionnel à `masse`).
2. **`Impulsion`** : pousser / frapper / projeter vers l'avant (applique une force réelle à l'objet tenu ou au contact ; si deux créatures poussent le même objet lourd dans le même sens, leurs forces s'additionnent).
3. **`Liaison`** : attacher / détacher l'objet tenu à un objet voisin ou l'ancrer au sol.

---

### Pilier 3 — Sens continus, spectre vocal et apprentissage par observation

#### 3.1 Perception visuelle à signatures continues
Au lieu de créer de nouveaux canaux à chaque palier (`OutilG/D`, `CoqueG/D`, `RepG/D`), doter les yeux stéréo de la perception d'une **signature continue courte** `(s0, s1, s2)` portée par chaque entité visible :
- Pour un `ObjetPhysique` : dérivée de ses propriétés réelles (dureté, masse, énergie/toxicité).
- Pour une `Creature` : dérivée de son espèce/morphologie et d'une **empreinte individuelle stable** (permettant la reconnaissance individuelle par la vue, sans canal `Reputation` dédié).

#### 3.2 Spectre vocal continu (3–4 bandes stéréo)
Étendre les deux signaux fixes (`SignalA`, `SignalB`) vers un **vecteur vocal continu de 3 ou 4 bandes de fréquence** perçu en stéréo gauche/droite :
- Coût métabolique proportionnel à l'énergie acoustique émise.
- Ouvre la possibilité de combinaisons simultanées, de séquences temporelles (syllabes) et de **langage compositionnel** (Palier 6) sans programmer de grammaire.

#### 3.3 Observation comportementale (cliquet culturel du Palier 5)
L'imitation actuelle de `culture.rs` copie directement une fraction des poids synaptiques entre voisins, ce qui fonctionne pour des biais simples mais échoue pour des séquences multi-étapes entre cerveaux de topologies différentes.
- En V2, une créature perçoit de manière neutre **l'action physique visible** d'un voisin proche (porte un objet, frappe, lie, mange, émet un son) et son **issue visible** (gain énergétique / douleur).
- Combinée aux *Fast Weights*, aux traces d'éligibilité et au neuromodulateur interne, cette perception rend possible une véritable **imitation comportementale** transmissible sur plus de 5 générations — y compris entre génomes différents.

---

### Pilier 4 — Protocole scientifique anti-overfitting (généralisation OOD)

Pour distinguer une véritable intelligence adaptative d'un réflexe spécialisé optimisé pour le score `IG`, chaque épreuve `genofauna-lab palierN` à partir du Palier 2 intégrera un **volet de généralisation hors-distribution (OOD)** :

- **Palier 2 (OOD)** : permuter aléatoirement les signatures individuelles des partenaires (allié vs tricheur) entre les manches — seule une créature qui *apprend pendant sa vie* réussit.
- **Palier 3 (OOD)** : faire varier la signature/taille des objets, introduire un obstacle ou un outil alternatif jamais vu en évolution — un pur réflexe fixe échoue.
- **Palier 4 (OOD)** : tester la coopération sur des configurations spatiales inédites et valider par **ablation causale de rôle** (retirer ou figer un partenaire doit faire chuter la réussite collective).
- **Palier 5 (OOD)** : protocole strict de ***cross-fostering*** (placer des nouveau-nés d'une lignée A dans une population B maîtrisant une technique, et prouver qu'ils acquièrent et transmettent la technique B sur `≥ 5` générations).

---

## 4. Plan de mise en œuvre incrémental (sans rupture)

Le Substrat V2 n'est **pas** une réécriture « big bang ». Il se déploie en quatre incréments successifs, chacun livrant une preuve mesurable et gardant les empreintes antérieures intactes :

| Incrément | Contenu | Preuve de validation attendue |
|---|---|---|
| **V2.1 — Cerveau méta-plastique** | Plasticité locale hétérogène (ABCD), traces d'éligibilité $e_{ij}$, neuromodulateur interne, coût métabolique honnête | Apprentissage intra-vie d'une séquence de 2–3 actions avec récompense différée ; ablation causale positive |
| **V2.2 — Mémoire rapide & signatures** | *Fast Weights* (4–8 emplacements L1) + signatures individuelles perceptibles | Réussite de l'épreuve **Palier 2** en généralisation OOD **sans la table codée en dur** de `memoire_sociale.rs` |
| **V2.3 — Physique combinatoire unifiée** | `ObjetPhysique` (masse, dureté, blocage, énergie `Energie(i64)`, liaison) + 3 actions génériques (`Prehension`, `Impulsion`, `Liaison`) + objets lourds coopératifs | Usage flexible d'objets (OOD Palier 3) + émergence spontanée de **coopération sur objets lourds** (Palier 4) + constructions/abris sans règles dédiées |
| **V2.4 — Spectre continu, modularité & GPU** | Spectre vocal continu (3–4 bandes stéréo), modules cérébraux à mutabilité propre, observation comportementale, accélération GPU/SIMD des noyaux chauds | Zéro *bloat* au-delà de `200+` câbles, cliquet culturel (Palier 5) et pré-émergence compositionnelle (Palier 6) sur la Grande Grille Citoyenne |

---

## 5. Limites assumées et honnêteté scientifique

Ce Substrat V2 **lève les verrous connus** qui bloquaient l'architecture V1 autour des Paliers 3–4, mais il ne transforme pas les Paliers 6 à 9 en promesse garantie :

- **Paliers 2 → 4** : objectifs d'ingénierie réalistes et atteignables avec le Substrat V2 + Grande Grille Citoyenne.
- **Palier 5 (culture cumulative)** : jalon scientifique majeur, réaliste avec V2.1–V2.4 mais nécessitant des itérations expérimentales sérieuses sur POET et les pressions écologiques.
- **Paliers 6 → 9** : programme de recherche ouverte à long terme — le Substrat V2 vise à rendre leur émergence *physiquement et cognitivement possible* sans jamais les scripter.
