# Genofauna — Feuille de route

Version : 13 décembre 2026 *(refonte orientée planète 3D jouable ; ancienne version archivée dans [`docs/ROADMAP_OLD.md`](ROADMAP_OLD.md))*
Porteur : Emmanuel (idées, pilotage) — code écrit par des outils de codage IA

## 1. Rappel du projet

Genofauna est un moteur de faune virtuelle évolutive : des créatures crédibles, surprenantes et légères, décrites par un génome (corps + cerveau).

- **Objectif à court et moyen terme :** construire **la planète Genofauna**, un écosystème vivant, simulable et **jouable en 3D sur un PC local**, organisé en **îlots et continents** aux biomes variés, avec migrations naturelles (*Stepping-Stone*) et échanges de créatures (d'abord par fichiers en solo, puis avec un monde central Genofauna).
- **Horizon final (inchangé) :** fournir des espèces légères et crédibles capables de peupler les futurs mondes virtuels, ainsi que les interactions avec l'humain et la domestication (reportées après la planète 3D jouable).

Architecture retenue :

- **Cœur partagé (`crates/genofauna-core`)** : génome, cerveau, physique, écologie, îlots et migrations — écrit une seule fois en Rust pur (sans entrées-sorties), compilé en bibliothèque native appelée par Unity.
- **Atelier d'évolution (`crates/genofauna-lab`)** : simulateur hors ligne en ligne de commande pour faire tourner l'évolution en accéléré sur CPU (en parallèle) et mesurer les écosystèmes.
- **Pont C (`crates/genofauna-ffi`)** et **Unity 6.7 LTS (`unity/GenofaunaViewer`)** : rendu 2D puis 3D, visualisation temps réel, interaction du propriétaire avec ses îlots.

## 2. Principes de travail

1. **Une démo visible à la fin de chaque étape.** On ne passe pas à l'étape suivante sans une démo qui marche.
2. **Déterminisme.** Chaque simulation part d'une graine aléatoire fixe. Une même graine donne exactement le même résultat.
3. **Mesurer dès le départ.** Vitesse de simulation, population par espèce et par îlot, énergie, taille des cerveaux : tout est enregistré.
4. **Simplicité d'abord (local avant réseau).** Chaque brique commence en solo local sur PC, avec des interfaces propres (files d'attente abstraites, sérialisation JSON autonome) qui préparent le distribué sans dette prématurée.
5. **Conservation de l'énergie.** Lors des migrations naturelles, chaque créature emporte son énergie (conservation exacte au niveau du continent/archipel) ; lors des imports manuels depuis un fichier, l'énergie est prélevée dans le `reservoir` tampon de l'îlot d'accueil (avec garde-fou pour ne jamais affamer les résidents).

## 3. Vue d'ensemble

| Étape | Statut | Démo de fin |
| --- | --- | --- |
| 1. Fondations | ✅ | Le projet Rust + Unity compile, Unity charge la bibliothèque native Rust |
| 2. Monde 2D minimal | ✅ | Un monde 2D à énergie fermée, nourriture, physique et collisions qui tourne seul |
| 3. Créature faite à la main | ✅ | Une créature câblée à la main (Braitenberg) va vers la nourriture |
| 4. Visionneuse Unity 2D | ✅ | On rejoue et inspecte une simulation enregistrée (`.gfrj`) dans Unity |
| 5. Évolution et écosystème stable (**Jalon 1**) | ✅ | Proies et prédateurs spécialisés qui évoluent et coexistent durablement (**8/8 sur 40 h**, 0 réensemencement, 0 omnivore) |
| 6. Continent `2 × 2` & migrations (local) | ✅ | 4 îlots locaux aux biomes variés (savane, forêt à obstacles, froid, aride), migrations hybrides (*Stepping-Stone*), rééquilibrage des réservoirs, différenciation mesurée sur 20 h et export autonome (JSON) |
| 7. Vie intérieure & apprentissage | ✅ | **7a ✅** : faim, peur, fatigue + essoufflement (+9,2 % pop dans les 4 biomes, fuite vs immobilisation) ; **7b ✅** : mémoire récurrente multi-échelles (CTRNN, `τ_i` évolutif) validée sur 40 h + graines neuves ([`PREUVES-ETAPE-7.md`](PREUVES-ETAPE-7.md)) |
| 8a. Temps réel interactif 2D (Unity 6.7) | ⏳ | Branchement FFI temps réel dans Unity 6.7, carte interactive du `2 × 2`, inspection, capture et import/export manuel |
| 8b. Planète jouable en 3D (**Jalon 2**) | ⏳ | Rendu 3D des biomes et reliefs, habillage 3D des organes et animation procédurale (cinématique inverse, ressorts) |
| 9. Planète *Cubed Sphere* & monde central | ⏳ | Planète complète (6 faces de cube, pôles/équateur, continents et îlots) et échanges asynchrones avec le serveur central Genofauna |
| 10. L'humain, domestication & mondes virtuels | ⏳ | Avatar humain (confiance, mémoire), domestication et croisements (NEAT), runtime gratuit et packs d'espèces pour les futurs mondes virtuels |

## 4. Détail des prochaines étapes (6 à 10)

### Étape 6 — Continent `2 × 2` & migrations (local)

**Objectif :** faire tourner un premier continent local de 4 îlots aux biomes distincts et prouver la spéciation locale + la recolonisation naturelle entre îlots adjacents.

- **Topologie générique par arêtes :** chaque îlot possède 4 bords (Nord, Sud, Est, Ouest) reliés à `(ilot_voisin, bord_arrivee)` — fonctionne pour un continent `2 × 2` plat en V1 et préparé sans refonte pour la *Cubed Sphere* de l'étape 9.
- **Biomes variés :** savane ouverte, forêt avec fourrés/obstacles (`[[fourres]]`), zone froide (`cout_froid_nord`), zone aride (nourriture rare).
- **Migrations physiques hybrides (*Stepping-Stone*) :** testées dès le `2 × 2` grâce à une grille mixte (pas de code mort) :
  - *Bords ouverts (2 frontières, ex. Savane ↔ Forêt) :* passage libre sur toute la longueur pour un flux fluide intra-continental.
  - *Passages localisés cycliques (2 frontières, ex. pont de glace vers l'îlot Polaire, gué saisonnier vers l'îlot Aride) :* ouverture cyclique (saisons, marées), avec *cooldown* individuel (anti ping-pong) et débit plafonné.
  - Files d'attente (*queues*) abstraites en mémoire entre îlots ; conservation stricte de l'énergie au niveau du continent en migration naturelle, et prélèvement sur le `reservoir` tampon en import manuel.
- **Sérialisation autonome :** format d'export JSON léger et versionné (génome, morphologie, lignée, îlot d'origine, champs extensibles pour l'étape 7) utilisé à la fois pour le transit entre îlots et l'import/export manuel de bestiaires.
- **Démo :** un continent `2 × 2` local tourne en parallèle dans `genofauna-lab archipel`, produit des espèces différenciées selon les biomes, et permet l'import/export manuel d'une créature d'un îlot à l'autre.

### Étape 7 — Vie intérieure & apprentissage (✅ validé)

- **7a — États internes (✅ validé) :** faim, peur, fatigue + essoufflement musculaire, ajoutés comme entrées du cerveau pour moduler les comportements (`+9,2 %` de population dans les 4 biomes, rythme de croisière sur la fatigue, fuite en savane vs immobilisation en forêt).
- **7b — Mémoire récurrente multi-échelles CTRNN (✅ validé) :** neurones cachés récurrents à constante de temps `τ_i` évolutive (`0,05 s` à `120 s`), saisons rapides (`120 s`), sérialisation légère `etats_caches` et ablation complète sur **140 h simulées** (`40 h` graines `1–4` + `30 h` graines neuves `101–104` — voir [`docs/PREUVES-ETAPE-7.md`](PREUVES-ETAPE-7.md)). Stabilité 4/4 et fixation CTRNN (`87–100 %` à 40 h) avec spécialisation des échelles de temps (`τ` longs herbivores vs courts carnivores).
- **Correctif CTRNN planifié (soirée du 13/12) :** équilibrer la probabilité d'ajout des câbles récurrents `cache → cache` et adoucir leurs poids initiaux pour éviter le gonflement cérébral observé en `aride` (vague 2) et réduire le creux d'exploration `0–12 h`, puis vérifier par un run ciblé.

### Étape 8a — Temps réel interactif 2D (Unity 6.7)

- **Temps réel dans Unity 6.7 LTS :** branchement direct d'Unity sur `genofauna-ffi` pour simuler le `2 × 2` en direct sans passer par des fichiers `.gfrj`.
- **Boucle de jeu complète en 2D :** vue carte du continent `2 × 2`, zoom sur un îlot, inspection d'une créature, capture et transfert manuel entre îlots, import/export de fichiers bestiaires.

### Étape 8b — Planète jouable en 3D (**Jalon 2**)

- **Passage en 3D :** rendu 3D des îlots et des biomes (relief simple, végétation/obstacles, climat).
- **Diversité alimentaire & ressources :** plusieurs espèces de plantes et fruits selon les biomes et les saisons (nutritifs, pauvres, **toxiques**), couplés à une **micro-mémoire associative à règle Delta** (apprentissage *one-shot* déclenché par les événements saillants : repas, intoxication, morsure).
- **Morphologies défensives & signaux sociaux (émergence permanente) :** compromis défenses/agilité (ex. carapace ou épines coûteuses en poids contre morsures) et organe de signal local (bioluminescence / cri d'alarme) pour déclencher comportements de troupeau, chasse coordonnée, parades et mimétisme.
- **Créatures expressives :** habillage 3D des organes (pattes, yeux, mâchoire) et animation procédurale (cinématique inverse, ressorts secondaires).

### Étape 9 — Planète *Cubed Sphere* & monde central

- **Planète complète :** grille carrée sur les 6 faces d'un cube (*Cubed Sphere*, sans distorsion aux pôles), pôles froids, équateur chaud, continents de `2 × 2` îlots et îlots isolés.
- **Échanges asynchrones en réseau :** connexion optionnelle des files d'attente frontalières vers un monde central tournant sur le serveur Genofauna (échanges automatiques ou manuels entre propriétaires de mondes).

### Étape 10 — L'humain, domestication & mondes virtuels

- **L'humain :** avatar contrôlé par le joueur (nourrir, effrayer), confiance et mémoire individuelle de chaque humain, tempérament hérité.
- **Domestication :** sélection de lignées par l'humain, reproduction sexuée et croisement génétique à marques d'innovation (NEAT) pour faire émerger de vraies espèces reproductivement isolées, lignées sauvages vs adoptées.
- **Diffusion :** runtime Unity gratuit et catalogue de packs d'espèces prêts à peupler les jeux vidéo et les futurs mondes virtuels.

## 5. Pistes d'améliorations en réserve (actées le 13 décembre 2026)

1. **Correctif CTRNN planifié ce soir (13/12) :** freiner la probabilité d'ajout des câbles récurrents `cache → cache` (pour supprimer le gonflement cérébral vu en `aride` vague 2) + initialisation douce des poids récurrents (pour réduire le temps d'exploration initial `0–12 h`), + run de vérification sur graines `101–104` (~35–40 min) ; modulation de gain légère pilotée par les états internes (`peur`, `fatigue`) en bonus ultérieur.
2. **Flore diverse + mémoire associative DeltaNet (`8b`) :** espèces de plantes nourrissantes/pauvres/toxiques et micro-matrice associative (`8 × 8` ou `16 × 16`) à écriture conditionnée par la surprise (apprentissage en un coup lors d'une intoxication ou après migration).
3. **Armes/défenses morphologiques & communication locale (`8b`) :** carapace/épines vs vitesse pour entretenir une course aux armements continue (effet Reine Rouge), + signal simple (bioluminescence / cri) pour cris d'alarme, meutes et bluff.
4. **Reproduction sexuée & spéciation NEAT (`9`–`10`) :** croisement entre créatures proches avec marques d'innovation, pour recombiner les innovations génétiques et faire émerger des espèces reproductivement isolées entre continents.
