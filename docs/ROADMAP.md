# Genofauna — Feuille de route

Version : 21 décembre 2026 *(refonte orientée **intelligence évolutive SOTA** sur PC local puis mode grille ; amélioration 3D majeure ensuite ; VR et domestication reportées à l'horizon lointain)*  
Porteur : Emmanuel (idées, pilotage) — code écrit par des outils de codage IA

## 1. Cap stratégique

Genofauna a pour objectif prioritaire à court et moyen terme de devenir **la simulation de vie artificielle et d'intelligence évolutive la plus riche possible** sur un PC local, puis en **mode grille (distribué)**, avec l'ambition de **dépasser l'état de l'art (SOTA)** (*The Bibites*, *Species: ALRE*, *JaxLife*, *POET*, *Flow-Lenia/ASAL*) sur :
- la **montée mesurable de l'intelligence** au fil des grands runs (apprentissage en vie, planification, mémoire spatiale, coopération, proto-langage, culture) ;
- la **complexification réelle des génomes et des cerveaux** sans plateau ni *bloat* ;
- une **écologie co-évolutive ouverte** (faune ↔ flore ↔ sol vivant ↔ niches construites ↔ méta-évolution PBT/POET).

Séquence actée :
1. **Atteindre et dépasser le SOTA en simulation** (Étapes 11 à 14, sur PC local puis en mode grille).
2. **Une fois cet objectif atteint, mener une grande refonte de la simulation 3D** et du jeu distribuable (Étape 15).
3. **À bien plus long terme**, ouvrir la rencontre VR solo, la domestication et les mondes virtuels (Étape 16).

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
| 15. Grande refonte 3D, jeu distribuable & site Web | ⏳ | Une fois le cap SOTA atteint : refonte visuelle et comportementale 3D majeure (nids, caches, parades, chasse coordonnée, anatomies avancées), interface complète hors debug, exécutables multi-plateformes et portail Web *(premières briques 11a déjà posées : accueil, sauvegarde, `Genofauna.exe`)* |
| 16. Horizon lointain — Rencontre VR, Domestication & mondes virtuels | ⏳ | Sanctuaire VR solo à échelle humaine, domestication sur plusieurs générations, lignées sauvages vs adoptées, runtime gratuit et catalogue d'espèces pour jeux et mondes virtuels |

---

## 4. Détail des prochaines étapes (11 à 16)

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

### Étape 15 — Grande refonte 3D, jeu distribuable & site Web *(après le cap SOTA)*

**Objectif :** une fois la simulation devenue la référence sur l'intelligence évolutive, **sublimer le rendu 3D et l'expérience utilisateur** pour donner vie à toute cette richesse comportementale.

- **Refonte 3D majeure :** rendu haute fidélité des nouveaux comportements (transport de nourriture, caches, nids, communication multi-canaux, flore évolutive, sol vivant, chasse coordonnée en meute, embuscades), anatomies et animations procédurales nettement enrichies.
- **Jeu complet & distribution :** interface moderne hors IMGUI debug, tutoriel doux, réglages graphiques, builds Windows/macOS/Linux *(socle Windows `Genofauna.exe` + sauvegarde/accueil déjà posé)*, site Web vitrine et bestiaire communautaire connecté à la grille.

### Étape 16 — Horizon lointain : Rencontre VR solo, Domestication & mondes virtuels

*(Volontairement reportée après le cap SOTA et la grande refonte 3D.)*

- **Sanctuaire VR solo :** rencontre à échelle humaine en réalité virtuelle (OpenXR) avec des champions issus des grands runs.
- **Domestication & mondes virtuels :** sélection de lignées par l'humain, mémoire individuelle des humains, runtime Unity/Unreal et catalogue d'espèces pour jeux vidéo et mondes virtuels.
