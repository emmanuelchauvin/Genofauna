# Étape 17 — Course aux Paliers 2 → 4 & Accélération SIMD des noyaux chauds

*Référence : `docs/ROADMAP.md` (§3 et §5) · Prérequis validés : Étapes 1 à 16 (Palier 1 atteint à `1 439 IG`, Grille Citoyenne live sur `grid.genofauna.com`, client 3D public sur `genofauna.com`).*

---

## 1. Objectif stratégique

Pour gravir collectivement les **Paliers cognitifs 2, 3 et 4 (`IG 2 000 → 4 999`)** grâce à la Grande Grille Citoyenne, deux verrous doivent tomber dans l'ordre :

1. **Débit de simulation (`17a`)** : multiplier le nombre d'heures simulées produites par chaque PC volontaire grâce à l'élimination des boucles $O(N^2)$ résiduelles et à la vectorisation SIMD (`AVX2` / `SSE2`, avec repli scalaire portable) des noyaux chauds — **sans jamais sacrifier le déterminisme bit à bit (`ChaCha8Rng`) ni la conservation exacte de l'énergie (`Energie(i64)`)**, et sans ajouter de dépendance externe dans `genofauna-core`.
2. **Briques physiques neutres & épreuves causales des Paliers 2 → 4 (`17b` → `17d`)** : introduire uniquement des lois physiques et capteurs strictement neutres (zéro comportement scripté, 100 % opt-in afin de laisser intactes toutes les empreintes historiques `1–16`), accompagnés chacun de leur épreuve causale anti-triche (`palier2`, `palier3`, `palier4`) branchée sur `genofauna-lab score`.

---

## 2. Sous-étapes et critères de validation

### 17a — Accélération SIMD & noyaux chauds (déterminisme bit à bit)

- **Point de référence mesuré (26 déc. 2026)** : `config/etape14e-stereo.toml`, `600 s` simulées (`4` îlots parallèles, jusqu'à `1 769` créatures vivantes) = **`14,11 s`**, empreinte archipel exacte **`4fa38f84328e144f`**, énergie globale exacte `2 000 000,0 / 2 000 000,0`.
- **Optimisations ciblées (zéro perte de déterminisme)** :
  1. **Grilles spatiales plates (`GrillePlate`) pour les signaux vocaux (`EmetteurSignal`) et les cris (`Crieur`)** : passage de $O(N^2)$ à $O(N \cdot k)$ dans `percevoir_et_decider`, avec bris d'égalité déterministe indépendant de l'ordre spatial (`(dom, Reverse(id))`).
  2. **Grille granules SoA (`GrilleGranulesSoA`) + filtre SIMD AVX2/SSE2 (`std::arch::x86_64`, détection runtime `is_x86_feature_detected!`)** : stockage contigu `xs / ys / especes` filtré par paquets de `8` (`AVX2`) ou `4` (`SSE2`) pour rejeter en quelques instructions les granules hors portée ou hors cône avant d'appeler la formule exacte `Oeil::visibilite` uniquement sur les candidats survivants (résultat **strictement bit à bit identique** au scalaire).
  3. **Réduction des calculs trigonométriques et caches CTRNN** : réutilisation de `(sin_corps, cos_corps)` dans l'audition stéréo, filtrage rapide des cris et des nids alliés, allègement des copies redondantes dans l'évaluation CTRNN (`cerveau.rs`) tout en préservant l'ordre exact des additions flottantes IEEE-754.
- **Preuve attendue** :
  - Gain mesurable et reproductible sur `config/etape14e-stereo.toml` (`600 s`) et sur un monde dense (`1 000+` créatures) ;
  - **Empreintes historiques 100 % identiques au bit près** (y compris `4fa38f84328e144f` sur `etape14e-stereo.toml` et tous les tests d'empreintes existants) ;
  - `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` au vert.

### 17b — Palier 2 (`2 000 – 2 999 IG`) : Mémoire sociale & reconnaissance individuelle

- **Règle d'isolation** : section `[memoire_sociale]` (`actif = false` par défaut → empreintes `1–16` strictement inchangées).
- **Mécanique physique neutre (zéro comportement scripté)** :
  - Chaque créature expose son identité individuelle à courte portée (dans le cône de vision / voisinage proche) ;
  - Chaque créature possède une mémoire associative bornée (ex. `12` individus récents, décroissance exponentielle lente, coût métabolique honnête proportionnel au gène `memoire_sociale ∈ [0 ; 1]`) qui associe chaque individu rencontré à une valence / réputation `r ∈ [−1 ; +1]` mise à jour par l'expérience vécue (interaction bénéfique : partage/proximité sûre/signal fiable → `+` ; interaction coûteuse : morsure reçue/conflit → `−`) ;
  - Deux entrées neuronales neutres ajoutées : `ReputationProche ∈ [−1 ; +1]` et `FamiliariteProche ∈ [0 ; 1]` (pour le congénère le plus visible/proche dans le champ perceptif).
- **Épreuve causale `genofauna-lab palier2`** :
  - Place le génome évalué en présence de deux partenaires indiscernables morphologiquement : un **allié fiable** (ne mord jamais / signale de façon cohérente) et un **agresseur/tricheur** (mord ou trahit après un premier contact) ;
  - Mesure la **différenciation comportementale individuelle** après rencontre + **ablation causale** de la mémoire sociale (`memoire_sociale = 0`) ;
  - Branche la vérification dans `genofauna-lab score` pour déverrouiller la bande **`2 000 – 2 999 IG`**.

### 17c — Palier 3 (`3 000 – 3 999 IG`) : Objets manipulables & outils simples

- Objets physiques neutres (pierres, coques dures contenant un bonus énergétique, branches bloquantes) sous conservation exacte `Energie(i64)`.
- Épreuve causale `genofauna-lab palier3` prouvant l'usage reproductible d'un objet neutre pour accéder à une ressource inaccessible sinon (avec contrôle sans objet).

### 17d — Palier 4 (`4 000 – 4 999 IG`) : Coopération à rôles différenciés

- Épreuve causale `genofauna-lab palier4` par ablation de rôle (rabatteur / intercepteur / guetteur) sur une tâche impossible pour un individu isolé ou des clones non coordonnés.
