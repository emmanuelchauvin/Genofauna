# Genofauna — Feuille de route

Version : 24 décembre 2026 *(mise à jour stratégique post-Palier 1 : **échelle officielle des 10 Paliers cognitifs `IG 0 → 10 000+`** jusqu'à l'**Horizon Proto-Humain**, **Grande Grille Citoyenne** en Étape 15 avant la grande refonte 3D en Étape 16)*  
Porteur : Emmanuel (idées, pilotage) — code écrit par des outils de codage IA

## 1. Cap stratégique

Genofauna a pour ambition de devenir **la simulation de vie artificielle et d'intelligence évolutive la plus riche possible**, animée par une **Grande Grille Citoyenne collaborative (*Genofauna@Home*)** où des milliers de passionnés unissent leur puissance de calcul pour faire gravir collectivement aux créatures 100 % évoluées une **échelle objective de 10 Paliers cognitifs** (de l'organisme réactif jusqu'à l'étoile polaire du **Palier 9 — Horizon Proto-Humain**) :
- une **montée mesurable, causale et vérifiable de l'intelligence** sans aucun comportement scripté (**Indice Genofauna `IG 0 → 10 000+`**, échelle logarithmique en difficulté de type Richter/Elo) ;
- une **complexification réelle des génomes et des cerveaux** sans plateau ni *bloat* ;
- une **écologie co-évolutive ouverte** (faune ↔ flore ↔ sol vivant ↔ niches construites ↔ méta-évolution PBT/POET distribuée).

Séquence actée :
1. **Atteindre et dépasser le SOTA + franchir le Palier 1 par pure évolution** (Étapes 1 à 14 — **✅ Accompli**).
2. **Poser le socle de la Grande Grille Citoyenne & l'échelle `IG`** (Étape 15 : relais HTTPS persistant, anti-triche déterministe, `genofauna-lab score`, worker léger multi-OS, tableau de bord web live).
3. **Mener la grande refonte 3D, le client grand public 1-clic et le site vitrine** branchés directement sur la Grille vivante (Étape 16, pour réunir des milliers de contributeurs).
4. **Conquérir collectivement les Paliers 2 → 8** en ajoutant à chaque palier ses briques physiques neutres et l'accélération SIMD/GPU (Étapes 17–18).
5. **À l'horizon lointain** : poursuivre la quête de l'étoile polaire **Palier 9 (Proto-Humain)**, ouvrir le sanctuaire VR solo, la domestication et les mondes virtuels (Étape 19).

Architecture retenue :
- **Cœur partagé (`crates/genofauna-core`)** : génome, cerveau, physique, écologie, flore co-évolutive, îlots et migrations — écrit une seule fois en Rust pur (sans entrées-sorties), déterministe, compilé en bibliothèque native appelée par Unity.
- **Atelier d'évolution (`crates/genofauna-lab`)** : simulateur hors ligne en ligne de commande pour faire tourner l'évolution en accéléré sur CPU (`rayon`), la méta-évolution PBT (`meta`), les tournois inter-époques (`tournoi`) et mesurer scientifiquement l'intelligence (MODES + thermomètre cognitif).
- **Pont C (`crates/genofauna-ffi`)** et **Unity 6.7 LTS (`unity/GenofaunaViewer`)** : visionneuse et planète 3D temps réel servant à inspecter les champions et écosystèmes ; refonte visuelle majeure planifiée à l'Étape 15.

## 2. Principes de travail

1. **Une preuve mesurable et/ou visible à la fin de chaque étape.** On valide chaque avancée cognitive par le thermomètre d'intelligence, les métriques MODES et des tournois inter-époques.
2. **Déterminisme strict.** Chaque simulation part d'une graine aléatoire fixe (`ChaCha8Rng`). Une même graine donne exactement le même résultat (séquentiel ou parallèle `rayon`).
3. **Mesurer avant de conclure.** Profondeur cérébrale, neurones cachés actifs, facultés combinées, évitement des toxines, chasse en meute/embuscade, tournois inter-époques : tout est tracé.
4. **Local d'abord, prêt pour la grille.** Chaque brique tourne efficacement sur PC local (Rust sans allocation inutile, parallélisme `rayon`), avec des interfaces propres (export JSON autonome, files de passage abstraites) préparant le mode grille distribué (Étape 14).
5. **Conservation exacte de l'énergie (`Energie(i64)`).** Aucune énergie créée ni perdue au millième près, y compris lors des migrations, de la construction de niche, de l'endozoochorie ou des échanges distribués.

## 3. Vue d'ensemble

| Étape | Statut | Démo / Preuve de fin |
| --- | --- | --- |
| 1. Fondations | ✅ | Le projet Rust + Unity compile, Unity charge la bibliothèque native Rust |
| 2. Monde 2D minimal | ✅ | Un monde 2D à énergie fermée, nourriture, physique et collisions qui tourne seul |
| 3. Créature faite à la main | ✅ | Une créature câblée à la main (Braitenberg) va vers la nourriture |
| 4. Visionneuse Unity 2D | ✅ | On rejoue et inspecte une simulation enregistrée (`.gfrj`) dans Unity |
| 5. Évolution et écosystème stable (**Jalon 1**) | ✅ | Proies et prédateurs spécialisés qui évoluent et coexistent durablement (**8/8 sur 40 h**, 0 réensemencement, 0 omnivore) |
| 6. Continent `2 × 2` & migrations (local) | ✅ | 4 îlots locaux aux biomes variés, migrations hybrides (*Stepping-Stone*), rééquilibrage des réservoirs, export autonome (JSON) |
| 7. Vie intérieure & mémoire récurrente | ✅ | **7a ✅** : faim, peur, fatigue + essoufflement ; **7b ✅** : mémoire récurrente multi-échelles CTRNN (`τ_i` évolutif) validée sur 140 h ([`PREUVES-ETAPE-7.md`](PREUVES-ETAPE-7.md)) |
| 8a. Temps réel interactif 2D (Unity 6.7) | ✅ | Branchement FFI temps réel dans Unity 6.7 (180–209 FPS), inspecteur vie intérieure + CTRNN, Top 10 Champions & bestiaire JSON ([`PREUVES-ETAPE-8a.md`](PREUVES-ETAPE-8a.md)) |
| 8b. Planète 3D & écologie profonde (**Jalon 2**) | ✅ | Grands espaces, terrain 3D, jour/nuit & saisons, créatures 3D articulées (143–233 FPS), flore diverse + DeltaNet, carapace/meutes/cri, vie aquatique & amphibie ([`Etape-8b.md`](Etape-8b.md)) |
| 9. Planète *Cubed Sphere* & faune aérienne | ✅ | **9a ✅** : Oiseaux & vol 3D ; **9b ✅** : Globe 6 faces + Planète 96 îlots + rendu 3D PBR ([`Etape-9.md`](Etape-9.md), [`PREUVES-ETAPE-9.md`](PREUVES-ETAPE-9.md)) |
| 10. Spéciation NEAT, cognition 10c, PBT & flore vivante (**Jalon 3**) | ✅ | **10a/10b/10c ✅** : reproduction sexuée NEAT, neuromodulation, camouflage, venin, olfaction, essaims, MODES ([`PREUVES-ETAPE-10.md`](PREUVES-ETAPE-10.md)) ; **PBT `genofauna-lab meta` ✅** (validation A/B `4/4` îlots sans béquille, ×4,2 carnivores, 101 espèces sur 40 h) ; **Thermomètre d'intelligence & tournois 10c ✅** ; **Sol vivant & flore co-évolutive N1+N2 ✅** (surpâturage, engrais carcasses, défense chimique relative, graines & endozoochorie) |
| 11. Plasticité synaptique générale (Hebb neuromodulé CTRNN) | ✅ | Règle d'Oja neuromodulée + rappel homéostatique sur CTRNN (`Genome::plasticite_hebb`, `Creature::neuromodulateur`), validée sur **48 h** (`3/4` îlots en `progression` MODES, `Δw = 0,052–0,070`, tournoi `×3,20`, `333/333` Rust, [`Etape-11.md`](Etape-11.md), [`PREUVES-ETAPE-11.md`](PREUVES-ETAPE-11.md)) |
| 12. Construction de niche physique : stockage, nids & objets | ✅ | Module `niche.rs` (saisie/dépôt `Energie(i64)`, nids/abris thermiques, protection caches, soin parental juvénile, hivers sévères 12b) + saut qualitatif 3D Unity (`1024×1024`, vent, forêt dense, glace polaire, hautes herbes, animations & nids 3D) ; validée sur **24 h** (`4/4` îlots en `progression` MODES, `40/40` nids, `3 636` dépôts, `19,8 %` porteurs, profondeur record `5,49`, `337/337` Rust, `37/37` Unity, [`Etape-12.md`](Etape-12.md), [`PREUVES-ETAPE-12.md`](PREUVES-ETAPE-12.md)) |
| 13. Communication multi-canaux, proto-langage & culture | ✅ | Module `culture.rs` (`SignalA/B`, `EcouteA/B`, `CapSignal`, imitation culturelle alignée & transfert `DeltaNet` anti-amnésie 13b, `StatsProtoLangage`) + test causal `genofauna-lab playback` & dictionnaires SVG ; validée sur **24 h** (`4/4` `progression`, `I(S;C) = 0,189 b` / pic `0,724 b`), **100 h continu** (complexité record `94,1`, `τ = 61,9 s`, `96 %` dialogue), **ablation 3 graines** et **playback causal** (`0,0 %` contrôle 12b vs **`54 %` / `CIC = 0,246 b`** en 13b, [`Etape-13.md`](Etape-13.md), [`PREUVES-ETAPE-13.md`](PREUVES-ETAPE-13.md)) |
| 14. Évolution ouverte SOTA, objectif **Palier 1** & mode Grille (distribué / cloud) | ✅ | **14a–14e ✅ & PALIER 1 ATTEINT par 100 % pure évolution** : mutations modulaires/symétriques, Bedau (`20/20`, `p < 10⁻⁵`), ablation `N = 5` (`19/20` MODES, `p = 2×10⁻⁵`), tournois `100 h` (`0 %` tuées), Mode Grille HTTP+JSON & dossier partagé, POET ouvert, audition stéréo bilatérale 14e (`CIC ×3,25`), **Méga-Run GCP `640,7 h` simulées** (`24` vCPUs, `11 760` échanges, `622 257` innovations Bedau, complexité pic `753,7`, `5/5` énergie exacte) et champion 100 % évolué [`genomes/champion-palier1-14e.json`](../genomes/champion-palier1-14e.json) (**`×5,92` survie**, **`CIC = 1,006 bit`**, `diff A/B = 98,8 pts`, `dir B = −0,093`, `359/359` Rust, [`Etape-14.md`](Etape-14.md), [`PREUVES-ETAPE-14.md`](PREUVES-ETAPE-14.md)) |
| 15. Socle « Grande Grille Citoyenne » & Score `IG` (`0 → 10 000`) | ✅ | **15a–15d ✅** : `genofauna-lab score` étalonné (`5a = 357`, `10c = 647`, `13b = 673`, `étalon = 1 093`, **`champion-palier1-14e = 1 439 IG`**, ablation plast. `+29,3 s`), relais v2 sécurisé & persistant (`--public --etat-dir`, `401`/`400`/`426`/`429`, `96` parcelles, anti-triche serveur `POST /soumettre-record`), `ureq`/`rustls` HTTPS natif, client 1-commande `genofauna-lab contribuer` (`--cpu`, `--horaires`), tableau de bord Web live (`GET /` + `/api/tableau-de-bord`), paquet Windows `2,76 Mo` & kit GCP Always Free `0 €/mois`, `370/370` Rust ([`Etape-15.md`](Etape-15.md), [`PREUVES-ETAPE-15.md`](PREUVES-ETAPE-15.md), [`GUIDE-GRILLE-CITOYENNE.md`](GUIDE-GRILLE-CITOYENNE.md)) |
| 16. Grande refonte 3D, client grand public 1-clic & site Web | ✅ | **16a–16d ✅** : FFI stéréo/Hebb/sol vivant + `gf_archipel_importer_genome_json` (énergie exacte), rendu 3D comportemental (ondes `SigA/B`, pavillons stéréo, Hebb, meutes, abri thermique nids, sol vivant) + `ReglagesGraphiques3D`, **migration 100 % UI Toolkit hors IMGUI** (`0` `OnGUI` dans `Planete3D`) avec inspecteur cérébral CTRNN vectoriel zoomable (`Painter2D`), jauge `IG`, radar 6 axes, tutoriel doux, connexion live Grille + injection 1-clic Hall of Fame + worker intégré, portail Web vitrine `web/` (CORS `OPTIONS`), build Windows autonome `Genofauna-Windows-x64.zip` (`43,48 Mo`, `Genofauna.exe` + `genofauna-lab.exe` embarqué), scripts Linux/macOS/Inno Setup & CI release (`373/373` Rust, `39/39` Unity EditMode, [`Etape-16.md`](Etape-16.md), [`PREUVES-ETAPE-16.md`](PREUVES-ETAPE-16.md)) |
| 17. Course aux Paliers 2 → 4 (Mémoire sociale, Outils simples, Coopération) & SIMD/GPU | ⏳ | Briques physiques neutres des Paliers 2 (reconnaissance individuelle & réputation), 3 (objets manipulables & outil simple) et 4 (rôles coopératifs), épreuves `palier2`/`palier3`/`palier4`, accélération SIMD/GPU des noyaux chauds |
| 18. Course aux Paliers 5 → 8 (Culture cumulative, Langage compositionnel, Outils en chaîne & ToM) | ⏳ | Cliquet culturel (*cross-fostering*), langage compositionnel & référence à l'absent, outils composites en chaîne & planification différée, théorie de l'esprit / enseignement actif, alimentés par la Grande Grille Citoyenne |
| 19. Horizon lointain — Étoile Polaire « Proto-Humain » (Palier 9), VR & mondes virtuels | ⏳ | Poursuite planétaire du **Palier 9 (`≥ 9 000 IG`)**, sanctuaire VR solo à échelle humaine, domestication sur plusieurs générations, runtime gratuit et catalogue d'espèces pour jeux et mondes virtuels |

---

## 4. Échelle officielle des 10 Paliers cognitifs — Indice Genofauna (`IG 0 → 10 000+`)

Pour piloter scientifiquement l'évolution et mobiliser la **Grande Grille Citoyenne**, la progression est mesurée sur une **échelle logarithmique en difficulté de type Richter / Elo** allant de **`0` à `10 000+ IG`** (`1 000` points par palier : le chiffre des milliers indique directement le Palier franchi).

### Principes de mesure (strictement agnostiques et anti-triche)
- **Zéro point pour le *bloat*** : l'`IG` ne récompense pas le nombre brut de neurones mais uniquement des **épreuves comportementales causales reproductibles** (`genofauna-lab score` / `palierN`).
- **Progression continue sans triche dans chaque tranche (`1 000 × k → 1 000 × k + 999`)** :
  - **`+0` à `+500 pts`** : maîtrise et robustesse du **Palier `k`** (ex. `champion-palier1-14e.json` ≈ **`1 430 IG`**) ;
  - **`+500` à `+999 pts`** : pré-émergence mesurable des critères causaux du **Palier `k+1`** ;
  - **Passage à `1 000 × (k+1)`** : débloqué uniquement par validation déterministe de l'épreuve officielle `genofauna-lab palier(k+1)` (impossible de franchir un palier en saturant les métriques d'un palier inférieur).
- **Calibrage réel des coûts Cloud GCP Spot** : fondé sur la mesure empirique du Méga-Run du 24/12/2026 (`24` vCPUs Spot `c2d-highcpu-8` → `640,7 h` simulées pour `~3–4 €`, soit `~0,005 € / h simulée` sur le moteur CPU actuel), corrigé de l'alourdissement des cerveaux/objets aux paliers supérieurs et des cycles d'essais (`×3–5`). *Au-delà du Palier 5, ces coûts sont des ordres de grandeur indicatifs à ±1 facteur 10.*

| Palier | Tranche `IG` *(log)* | Verrou cognitif unique *(100 % causal)* | Archétype biologique | Effort calcul estimé *(h simulées)* | Coût estimé **Cloud GCP Spot** *(CPU actuel)* | Équivalent **Grille Citoyenne** *(PC volontaires, 8 h/nuit)* | Statut |
|---|---:|---|---|---:|---:|---:|:---:|
| **0** | **`0 – 999`** | Survie écologique, mémoire individuelle (`CTRNN`), apprentissage en vie (`DeltaNet`/`Hebb`), nids | Insecte / Poisson | `10¹ – 10² h` | **`< 1 €`** | `1` PC × `1–2 h` | **✅ Atteint** |
| **1** | **`1 000 – 1 999`** | **Communication causale** multi-canaux (`CIC ≥ 0,30 b`, `SigA ≠ SigB`, directionnalité stéréo) | Oiseau grégaire | `~10³ h` | **`~5 – 20 €`** *(mesuré : `~4 €` le run)* | `1` PC × `2–3` nuits | **✅ Atteint** *(`1 439 IG` mesuré)* |
| **2** | **`2 000 – 2 999`** | **Mémoire sociale & reconnaissance individuelle** *(distinguer allié fiable vs tricheur / parentèle)* | Rongeur social / Oiseau territorial | `~10⁴ h` | **`~80 – 300 €`** | `15` PC × `2` sem. | 🎯 Prochain cap |
| **3** | **`3 000 – 3 999`** | **Manipulation d'objets & outil simple** *(utiliser 1 objet neutre : casser, bloquer, consolider)* | Loutre / Pieuvre / Corvidé | `~5×10⁴ – 10⁵ h` | **`~500 – 2 500 €`** | `80` PC × `1` mois | 🔭 |
| **4** | **`4 000 – 4 999`** | **Coopération à rôles différenciés** *(rabatteur/intercepteur, guetteur — prouvé par ablation)* | Loup / Orque / Chimpanzé | `~2×10⁵ – 10⁶ h` | **`~3 000 – 20 000 €`** | `300` PC × `2` mois | 🔭 |
| **5** | **`5 000 – 5 999`** | **Culture cumulative (« cliquet culturel »)** *(amélioration sur ≥ 5 générations prouvée par cross-fostering)* | Cétacé / Corbeau calédonien | `~10⁶ – 5×10⁶ h` | **`~20 000 – 150 000 €`** | `1 000` PC × `3` mois | 🔭 |
| **6** | **`6 000 – 6 999`** | **Langage compositionnel & référence déplacée** *(combiner 2 signaux = sens nouveau ; évoquer l'absent)* | Primate avancé / Perroquet gris | `~5×10⁶ – 3×10⁷ h` | **`~150 000 € – 1 M€`** | `3 000` PC × `6` mois | 🔭 |
| **7** | **`7 000 – 7 999`** | **Outils composites en chaîne & planification différée** *(fabriquer A pour obtenir B ; anticiper un besoin)* | Homininé archaïque | `~3×10⁷ – 2×10⁸ h` | **`~1 M€ – 10 M€`** | `10 000` PC × `1` an | 🔭 |
| **8** | **`8 000 – 8 999`** | **Théorie de l'esprit, enseignement actif & normes** *(tromperie selon champ de vision d'autrui, démonstration aux jeunes)* | Hominidé tardif | `~2×10⁸ – 10⁹ h` | **`~10 M€ – 80 M€`** | `30 000` PC × `1–2` ans *(avec GPU)* | 🔭 |
| **9** | **`9 000 – 10 000+`** | **★ Horizon Proto-Humain** *(division stable du travail, échange, culture technique & symbolique cumulative, aménagement territorial)* | **Proto-Humain** *(étoile polaire)* | `> 10⁹ h` | **`> 80 M€`** *(irréaliste en cloud solo)* | **Grille mondiale + GPU + percées algo** | ★ Horizon ultime |

*(Constat clé : au-delà du Palier 3–4, la combinaison **Grande Grille Citoyenne + accélération SIMD/GPU + percées algorithmiques** devient la seule voie réaliste pour gravir les derniers paliers.)*

---

## 5. Détail des étapes (11 à 19)

### Étape 11 — Plasticité synaptique générale (Hebb neuromodulé sur CTRNN)

**Objectif :** dépasser le cadre des poids figés à la naissance (et du seul `DeltaNet` `4 × 4` sur la flore) pour que les créatures **apprennent de vrais comportements moteurs, de chasse, de fuite et sociaux au cours de leur vie**.

- **Câbles plastiques évolutifs :** chaque câble du génome peut porter des coefficients de plasticité hebbienne (règle ABCD / Oja bornée), modulés par un signal de neuromodulation interne (variation d'énergie, pic de peur, satiété).
- **Compromis métabolique :** la plasticité synaptique a un coût énergétique afin de n'être sélectionnée que là où elle apporte un avantage cognitif réel.
- **Validation :** ablation avec/sans plasticité sur runs longs + thermomètre d'intelligence + tournois inter-époques démontrant une adaptation rapide à un biome inconnu ou à un nouveau prédateur.

### Étape 12 — Construction de niche physique : stockage, nids & manipulation d'objets

**Objectif :** franchir le verrou cognitif identifié sur le SOTA (*JaxLife*) — donner à la faune la capacité de **modifier physiquement son environnement local** pour déclencher planification et mémoire spatiale longue.

- **Transport & stockage de nourriture :** sortie motrice de saisie/dépôt permettant de constituer des caches énergétiques (utiles face aux saisons asymétriques et au surpâturage), en conservation exacte `Energie(i64)`.
- **Nids & abris :** zones construites/entretenues offrant un abri aux juvéniles ou un repère thermique la nuit/en polaire, créant un attachement spatial et une défense territoriale.
- **Validation :** émergence spontanée de caches saisonnières ou de nids, allongement mesuré des constantes de temps `τ` du CTRNN et hausse de la profondeur cérébrale.

### Étape 13 — Communication multi-canaux, proto-langage & culture émergente

**Objectif :** faire émerger une **intelligence collective et culturelle** dépassant le simple cri scalaire.

- **Signaux multi-canaux :** 2 à 3 canaux vocaux/visuels continus émis et perçus, permettant l'émergence de signaux différenciés (ex. prédateur aérien vs terrestre, ressource riche, ralliement de meute).
- **Imitation & transmission culturelle :** couplage entre observation des alliés, signaux et plasticité synaptique (Étape 11) pour qu'une innovation comportementale se propage horizontalement au sein d'une espèce et se transmette aux juvéniles.
- **Validation :** mesure d'information mutuelle entre signaux émis, contexte écologique et réaction des receveurs (preuve objective d'un proto-langage fonctionnel).

### Étape 14 — Évolution ouverte SOTA, objectif « Palier 1 » & mode Grille (distribué multi-PC / GPU)

**Objectif :** casser définitivement les plafonds d'échelle d'un seul PC en passant à une **grille distribuée** d'écosystèmes co-évolutifs, franchir par **pure évolution** le cap du **Palier 1** *(insecte social avancé / oiseau grégaire : dialectes causaux différenciés, culture cumulative, coordination spatiale)* et prouver que Genofauna surpasse le SOTA.

- **Mode Grille distribué :** connexion asynchrone de plusieurs nœuds/PC faisant tourner chacun des continents ou îlots aux conditions variées, avec échanges de migrants (`CreatureExportee` JSON) et de génomes d'espèces via files d'attente réseau.
- **Méta-évolution POET/PBT distribuée & mutations modulaires :** extension de `genofauna-lab meta` en boucle ouverte multi-îlots (transfert d'espèces entre environnements de difficulté croissante) + pistes de mutations structurelles symétriques/modulaires pour franchir les vallées combinatoires identifiées à l'Étape 13.
- **Portage des noyaux chauds (optionnel GPU / SIMD)** si nécessaire pour multiplier les populations et la vitesse simulée.
- **Critères de validation SOTA & Palier 1 (strictement agnostiques, sans aucun comportement scripté) :**
  1. **Battre le « Boss » fait main (`genomes/etalon-palier1.json`) sur les deux tableaux** : en survie/duel écologique *(déjà atteint `×4,5`)* **et** en richesse communicationnelle causale par pure évolution (**`CIC causal ≥ 0,30 bit`**, différenciation causale prouvée entre `SigA` et `SigB`, et effet directionnel net via `CapSignal` dans au moins un biome) ;
  2. **Preuve d'open-endedness académique** : **activité évolutive de Bedau** positive, **tournois inter-époques** (`t_fin` bat `t_début` sur `≥ 100 h`) et **étude d'ablation multi-graines (`N ≥ 5`)** statistiquement significative.
- **Horizon recherche ultérieur (« Palier 2 » — corvidé / petit mammifère social) :** *après* validation du Palier 1 en mode Grille, extension optionnelle vers une physique combinatoire (objets/matériaux manipulables), une mémoire sociale individuelle et un proto-langage compositionnel.

### Étape 15 — Socle « Grande Grille Citoyenne » (*Genofauna@Home*) & Score `IG`

**Objectif :** transformer le mode Grille privé de l'Étape 14 en une **infrastructure collaborative publique, sécurisée et anti-triche**, capable de fédérer des contributeurs autour de la jauge mondiale `IG` avant même la sortie du grand client 3D.

- **Relais public sécurisé & persistant :** HTTPS/TLS, authentification légère par jeton de contributeur, stockage persistant (SQLite/PostgreSQL) des files de migrants, parcelles planétaires et records, *rate-limiting* et quarantaine anti-spam.
- **Échelle officielle `genofauna-lab score` (`IG 0 → 10 000`) & anti-triche déterministe :** calcul reproductible du score `IG`, rejeu/vérification serveur des lignées candidates à un record (`proof-of-evolution` s'appuyant sur `ChaCha8Rng`) pour empêcher tout génome bricolé à la main.
- **Client worker léger multi-OS :** binaire autonome Windows/Linux/macOS (sans Unity requis), versionnage strict du protocole, réglage simple du budget CPU et des plages horaires (« tourner la nuit »).
- **Tableau de bord web live (v1) :** jauge mondiale de l'Indice Genofauna `IG`, progression vers le Palier suivant, carte des nœuds actifs et Hall of Fame des découvreurs.

### Étape 16 — Grande refonte 3D, client grand public 1-clic & site Web

**Objectif :** sublimer le rendu 3D et l'expérience utilisateur en **branchant Unity en direct sur la Grande Grille Citoyenne et la jauge `IG`**, afin d'attirer des milliers de passionnés.

- **Refonte 3D & UI majeure :** rendu haute fidélité des comportements (transport de nourriture, caches, nids, communication stéréo multi-canaux, flore évolutive, sol vivant, chasse en meute, embuscades), anatomies/animations enrichies, interface moderne hors IMGUI avec inspecteur cérébral zoomable et jauge `IG` temps réel.
- **Jeu complet & distribution 1-clic :** tutoriel doux, réglages graphiques, mode *« Contribuer à la Grille »* intégré, installeurs Windows/macOS/Linux *(socle Windows `Genofauna.exe` + sauvegarde/accueil déjà posé)* et site Web vitrine communautaire.

### Étape 17 — Course aux Paliers 2 → 4 (Mémoire sociale, Outils simples, Coopération) & SIMD/GPU

**Objectif :** débloquer les briques physiques neutres des **Paliers 2, 3 et 4** sans jamais scripter de comportement, et multiplier le débit de calcul des volontaires.

- **Palier 2 (`2 000 – 2 999 IG`) :** identité individuelle perceptible à courte portée et mémoire sociale (réputation / partenaire fiable vs profiteur), épreuve `genofauna-lab palier2`.
- **Palier 3 (`3 000 – 3 999 IG`) :** objets neutres manipulables et physique combinatoire simple (saisir, déplacer, bloquer, casser, consolider), épreuve `genofauna-lab palier3`.
- **Palier 4 (`4 000 – 4 999 IG`) :** épreuves de coopération à rôles différenciés (validation causale par ablation de rôle), épreuve `genofauna-lab palier4`.
- **Accélération SIMD / GPU :** vectorisation et/ou portage GPU des noyaux chauds (perception spatiale, évaluation CTRNN) pour multiplier par `×5` à `×30` la puissance de chaque PC de la Grille.

### Étape 18 — Course aux Paliers 5 → 8 (Culture cumulative, Langage compositionnel, Outils en chaîne & ToM)

**Objectif :** franchir collectivement les grands paliers de cognition supérieure grâce à la **Grande Grille Citoyenne** et à la co-évolution POET à l'échelle planétaire.

- **Palier 5 (`5 000 – 5 999 IG`) :** culture cumulative (« cliquet culturel ») prouvée par protocole causal de *cross-fostering* sur `≥ 5` générations.
- **Palier 6 (`6 000 – 6 999 IG`) :** langage compositionnel (généralisation *zero-shot* de combinaisons de signaux) et référence spatiale/temporelle à l'absent.
- **Palier 7 (`7 000 – 7 999 IG`) :** physique d'assemblage d'outils composites en chaîne (fabriquer A pour obtenir B) et planification multi-étapes différée.
- **Palier 8 (`8 000 – 8 999 IG`) :** théorie de l'esprit élémentaire (tromperie selon le champ de vision d'autrui), enseignement actif coûteux aux juvéniles et normes sociales.

### Étape 19 — Horizon lointain : Étoile Polaire « Proto-Humain » (Palier 9), Sanctuaire VR & mondes virtuels

- **Étoile Polaire — Palier 9 (`9 000 – 10 000+ IG`) :** quête ouverte d'une proto-civilisation émergente minimale (division stable du travail, échange/partage, savoir-faire technique et langage symbolique cumulatifs, aménagement coordonné d'un territoire).
- **Sanctuaire VR solo :** rencontre à échelle humaine en réalité virtuelle (OpenXR) avec des champions issus de la Grande Grille.
- **Domestication & mondes virtuels :** sélection de lignées par l'humain, mémoire individuelle des humains, runtime Unity/Unreal et catalogue ouvert d'espèces pour jeux vidéo et mondes virtuels.
