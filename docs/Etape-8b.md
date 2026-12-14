# Genofauna — Étape 8b : Planète jouable en 3D (Jalon 2)

Version : 13 décembre 2026
Prérequis : étape 8a close (`docs/PREUVES-ETAPE-8a.md`, continent `2 × 2` temps réel dans Unity 6.7 LTS à 180–209 FPS, Top 10 Champions, transfert & bestiaire).

---

## 1. Vision & découpage anti-tunnel

L'observation directe du continent en 8a a mis en lumière la cible exacte du **Jalon 2** : passer d'un « microcosme dense en 2D » (`150 × 150`) à une **vraie nature 3D respirante**, riche en géographie, en rythmes naturels et en comportements collectifs durables.

Pour respecter le principe n°1 (**une démo visible à chaque sous-étape**, jamais de tunnel de plusieurs semaines), l'étape 8b est découpée en **3 sous-étapes autonomes et testables** :

| Sous-étape | Statut | Objectif principal | Démo visible |
| :--- | :---: | :--- | :--- |
| **8b.1 — Grands espaces, relief 3D, eau & jour/nuit** | ✅ | Agrandir les îlots (`400 × 400`), terrain 3D déterministe (montagnes/cols, lacs, rivières/gués, enclaves naturelles & nourriture en patchs), cycle jour/nuit (compromis diurne/nocturne) et saisons asymétriques | Validé : scène 3D `Planete3D.unity` (173–255 FPS), **4/4 îlots stables à 20 h** (`target/evolution-8b1-20h-v2`, `29 767` migrations, `0` omnivore, `85–100 %` CTRNN, prédateurs diurnes vs proies nocturnes, `276/276` tests Rust + `24/24` Unity) |
| **8b.2 — Créatures 3D & animation procédurale** | ✅ | Habillage 3D des créatures dérivé du génome (corps, yeux, mâchoire, pattes articulées), IK légère + ressorts secondaires, arbres/rochers 3D | Validé : scène `Planete3D.unity` à 199–233 FPS avec 1 400–1 765 créatures articulées (2–4 paires de pattes IK, yeux lumineux la nuit, mandibules/oreilles, crête CTRNN, LOD auto), décors 3D par biome (`Décors`), glissement doux sur berges (`277/277` tests Rust + `1/1` empreinte Étape 3 + `24/24` Unity EditMode) |
| **8b.3 — Écologie profonde & émergence sans fin** | ✅ | **8b.3a ✅** : flore diverse + micro-mémoire associative DeltaNet (`70,5–83,8 %` herbivores vs `0 %` carnivores en 4 h) ; **8b.3b ✅** : carapace + canal `Allie` + sortie `Cri` + effet tenaille de meute (`74,6–100 %` `Allie`, `99,6–100 %` `Cri` contextuel en savane/polaire) ; **8b.3c ✅** : gène continu `aquatique ∈ [0 ; 1]` + algues dans lacs/rivières (`45` poissons purs `100 %` aquatiques en forêt, `64,8 %` amphibies en savane, `85,7 %` terrestres en polaire en 4 h) | Validé : planète complète 8b.3 dans `Planete3D.unity` (poissons à nageoires, amphibiens, algues, carapace 3D, ondes de cri, baies colorées, `288/288` tests Rust + `27` tests Unity EditMode) |

---

## 2. Sous-étape 8b.1 — Grands espaces, relief 3D, eau & temps naturel

### 2.1 Grands espaces (`400 × 400` par îlot)
- Passer d'îlots `150 × 150` (~450 créatures, densité « boîte de Petri ») à **`400 × 400`** (surface **×7,1**) pour un effectif comparable (~350–500 créatures/îlot) :
  - territoires naturels, troupeaux espacés, déplacements entre oasis/vallées ;
  - coût CPU quasi neutre (la grille spatiale est en $O(N)$ et les collisions diminuent) ;
  - la **mémoire CTRNN** devient un vrai atout car une créature ne voit plus tout l'îlot d'un seul regard.
- Ajuster proprement la portée de repousse / taille de cellule de grille et conserver les configs `150 × 150` pour les empreintes historiques 1–7.

### 2.2 Carte d'altitude & hydrologie déterministe dans `genofauna-core`
Tout le terrain reste **calculé par le cœur Rust** (zéro règle dupliquée dans Unity) via une nouvelle structure optionnelle `Terrain` (désactivée par défaut → empreintes 1–8a inchangées) :
- Grille régulière d'altitude `h(x, y)` générée de façon 100 % déterministe à partir de la graine de l'îlot + profil du biome (`savane` vallonnée avec lac, `foret` traversée par une rivière + 2 gués, `polaire` chaîne de montagnes + col central, `aride` canyon + oasis centrale).
- **Règles physiques simples et réalistes :**
  - **Eau (`h < niveau_eau`) :** zone aquatique ; bloque les créatures purement terrestres (elles longent les rives et franchissent uniquement aux **gués** où `h ≥ niveau_eau`), puis praticable par les amphibies/aquatiques en 8b.3.
  - **Montagnes / fortes pentes (`|∇h| > seuil_falaise` ou `h > altitude_max`) :** infranchissables (sauf aux **cols**), et sur les pentes praticables la montée coûte un supplément d'effort proportionnel à la pente positive (la descente facilite l'élan).
  - **Végétation liée au terrain :** les plantes poussent mieux près de l'eau et en vallée, jamais sous l'eau profonde ni sur les sommets rocheux → crée des **oasis, berges fertiles et cols stratégiques** sans script ad hoc !
- **FFI & Rendu Unity 3D :**
  - `gf_archipel_terrain_ilot(archipel, rang, ...)` transfère la grille d'altitude **une seule fois au chargement** ;
  - Unity génère un **maillage terrain 3D** coloré par altitude/pente/biome (sable/herbe/forêt/roche/neige) + un plan d'eau translucide pour les lacs/rivières ;
  - Caméra 3D libre (orbite, inclinaison, zoom, suivi de créature en 3e personne, bascule rapide vue satellite `2 × 2` ↔ plongée sur un îlot).

### 2.3 Cycle jour / nuit & saisons asymétriques
- **Cycle jour / nuit (`duree_jour_s`, ex. 180 s = 3 min) :**
  - Éclairement global `lumiere(t) ∈ [0,15 ; 1,0]` : la nuit, la portée effective des yeux est réduite selon `lumiere(t)`, sauf si la créature porte un gène **`vision_nocturne ∈ [0 ; 1]`** (qui compense l'obscurité en échange d'un coût métabolique continu sur les yeux) ;
  - Légère baisse de température nocturne (`cout_froid` accru la nuit) incitant les diurnes à ralentir / se reposer ;
  - Dans Unity 3D : lumière directionnelle (soleil/lune) synchronisée sur `lumiere(t)` pour un cycle visuel spectaculaire.
- **Saisons asymétriques (`amplitude_saison_debit`) :** en plus du déplacement géographique de la zone fertile, modulation douce du débit global de végétation (printemps/été généreux vs hiver plus sec et plus froid).

---

## 3. Sous-étape 8b.2 — Créatures 3D expressives & animation procédurale

- **Corps 3D générés depuis le génome (pas d'assets figés) :**
  - Corps ellipsoïdal / segmenté mis à l'échelle par `rayon`, teinté selon le régime/biome/lignée (et portant la carapace en 8b.3) ;
  - Yeux 3D orientés exactement selon `paires_yeux` (angle, taille reflétant la portée, pupilles lumineuses si `vision_nocturne > 0,5`) ;
  - Mâchoires / mandibules 3D animées lors des morsures chez les carnivores ;
  - Pattes articulées (2 à 4 paires selon taille/force) ou nageoires qui s'animent par **cinématique inverse simple** calée sur la vitesse et l'effort moteur (pas lent au repos, foulée rapide en sprint) ;
  - **Ressorts secondaires** sur la tête / queue / antennes pour donner du poids, de la vie et traduire visuellement la **peur** (frémissement) et la **fatigue** (tête basse).
- **Végétation et obstacles 3D :** buissons/arbres 3D dans les fourrés, rochers sur les crêtes, plantes 3D qui apparaissent/disparaissent en douceur.

---

## 4. Sous-étape 8b.3 — Écologie profonde & émergence sans fin

1. **Flore diversifiée + micro-mémoire associative DeltaNet :**
   - Plusieurs espèces de granules/plantes (ex. herbe courante, fruits riches saisonniers, **baies toxiques** reconnaissables à un canal couleur/signature visuelle qui peut varier d'un biome à l'autre) ;
   - Ajout optionnel dans `genofauna-core` d'une **micro-matrice associative `M_t` (`8 × 8`) à règle Delta** déclenchée par la **surprise** (variation brutale d'énergie/douleur) : apprentissage en un coup d'un aliment toxique pendant la vie et réapprentissage après migration.
2. **Armes / défenses & chasse en meute (course aux armements continue) :**
   - Gène **`carapace ∈ [0 ; 1]`** : réduit les dégâts de morsure subis mais augmente la masse et le coût métabolique (fait émerger des proies blindées lentes face aux proies agiles rapides) ;
   - **Canal visuel « allié / signal » + sortie « cri / bioluminescence » (`[0 ; 1]`)** : permet aux proies de donner l'alerte au troupeau et aux prédateurs de se repérer et **chasser en meute** des proies trop grosses/blindées pour un individu solitaire.
3. **Vie aquatique & amphibie :**
   - Gène continu **`aquatique ∈ [0 ; 1]`** (sur le modèle de `regime`) : `0` = terrestre pur (bloqué par l'eau), `0,5` = amphibie (passe terre et eau à vitesse moyenne), `1` = aquatique pur (rapide dans lacs/rivières, bloqué sur terre) → peuplement autonome des lacs, rivières et côtes !

---

## 5. Ordre d'exécution recommandé et validation

Chaque sous-étape (`8b.1`, `8b.2`, `8b.3`) suit la même discipline stricte :
1. Implémentation pure dans `genofauna-core` avec `Default` désactivé (empreintes 1–8a intouchées) et tests unitaires de conservation d'énergie + déterminisme ;
2. Validation écologique en accéléré dans `genofauna-lab` (stabilité 4/4, ablation prouvant l'émergence réelle : diurnes vs nocturnes, espèces de vallées/lacs, meutes, apprentissage DeltaNet) ;
3. Rendu 3D temps réel dans Unity 6.7 LTS + tests EditMode verts + démo jouable avant de passer à la sous-étape suivante.
