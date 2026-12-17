# Genofauna — Feuille de route

Version : 14 décembre 2026 *(refonte orientée planète 3D jouable, jeu distribuable & rencontre VR ; ancienne version archivée dans [`docs/ROADMAP_OLD.md`](ROADMAP_OLD.md))*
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
| 8a. Temps réel interactif 2D (Unity 6.7) | ✅ | Branchement FFI temps réel dans Unity 6.7 (180–209 FPS, 4 biomes, ponts cycliques), inspecteur vie intérieure + cerveau CTRNN, Top 10 Champions, transfert direct & bestiaire JSON ([`PREUVES-ETAPE-8a.md`](PREUVES-ETAPE-8a.md)) |
| 8b. Planète jouable en 3D (**Jalon 2**) | ✅ | Grands espaces (`400 × 400`), terrain 3D (montagnes/lacs/rivières/enclaves), cycle jour/nuit & saisons asymétriques, créatures 3D articulées (143–233 FPS), flore diverse + DeltaNet, carapace + canal allié/cri, vie aquatique & amphibie (`288/288` Rust, [`Etape-8b.md`](Etape-8b.md)) |
| 9. Planète *Cubed Sphere* & faune aérienne | ✅ | **9a ✅** : Oiseaux & vol 3D ; **9b ✅** : planète *Cubed Sphere* 6 faces + Planète 96 îlots (`4 × 4 × 6`, 4 actifs + 92 verrouillés) + rendu 3D PBR 512×512 ([`Etape-9.md`](Etape-9.md), [`PREUVES-ETAPE-9.md`](PREUVES-ETAPE-9.md)) *(échanges réseau reportés à l'étape 11)* |
| 10. Évolution profonde, complexité & intelligence | ⏳ | Reproduction sexuée & spéciation NEAT, cerveaux plus profonds + apprentissage continu, anatomies & comportements collectifs complexes (émergence d'espèces durables et intelligentes) |
| 11. Jeu Genofauna distribuable, site Web & réseau | ⏳ | Jeu complet jouable (accueil, gestion de domaine/îlot, taxonomie/bestiaire, sauvegardes), exécutable téléchargeable/installable (Windows/Mac/Linux), site Web vitrine + partage de génomes et **échanges asynchrones réseau (ex-9c)** sur planètes 96 îlots |
| 12. Rencontre VR solo avec des champions | ⏳ | Sanctuaire 3D en Réalité Virtuelle (VR) à échelle humaine : importer quelques champions évolués et observer leurs réactions en direct face à un humain (curiosité, fuite, approche, nourrissage à la main, confiance) |
| 13. Domestication & mondes virtuels | ⏳ | Domestication à grande échelle (lignées sauvages vs adoptées, mémoire des humains), runtime Unity gratuit et catalogue de packs d'espèces prêts à peupler les jeux vidéo et futurs mondes virtuels |

## 4. Détail des prochaines étapes (6 à 13)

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

### Étape 8a — Temps réel interactif 2D (Unity 6.7) (✅ validé)

- **Temps réel dans Unity 6.7 LTS :** branchement direct d'Unity sur `genofauna-ffi` (parallèle `rayon`, 120–209 FPS sur 4 îlots / ~1 600 créatures) sans passer par des fichiers `.gfrj`.
- **Boucle de jeu complète en 2D :** vue carte du continent `2 × 2`, zoom par îlot, étiquettes de biomes, ponts cycliques dynamiques, inspecteur vie intérieure + cerveau CTRNN vivant, **moteur de recherche & Top 10 Champions** (`T`, recherche par `#ID`, 6 critères), transfert manuel inter-îlots à énergie exacte et import/export bestiaire JSON ([`docs/PREUVES-ETAPE-8a.md`](PREUVES-ETAPE-8a.md)).

### Étape 8b — Planète jouable en 3D (**Jalon 2**)

Découpée en **3 sous-jalons progressifs** avec démo visible à la fin de chacun (spécification détaillée dans [`docs/Etape-8b.md`](Etape-8b.md)) :
- **8b.1 — Grands espaces, relief 3D, eau & cycle jour/nuit (✅ validé) :** îlots `400 × 400` (surface ×7,1), carte d'altitude & de fertilité déterministe dans `genofauna-core` (montagnes & cols, lacs avec île-enclave & isthme, rivière à 2 gués, clairières-enclaves, oasis & canyons, nourriture en patchs), cycle jour/nuit avec compromis biologique diurne/nocturne (`vision_nocturne` + éblouissement à midi) et saisons asymétriques ; validé **4/4 îlots à 20 h** (`target/evolution-8b1-20h-v2`, `85–100 %` CTRNN, `0` omnivore, `1 080 000 / 1 080 000` énergie) et scène 3D temps réel `Planete3D.unity` (173–255 FPS, `276/276` tests Rust + `24/24` Unity EditMode).
- **8b.2 — Créatures 3D expressives & animation procédurale (✅ validé) :** habillage 3D des organes dérivés du génome (corps aligné sur la pente, roulis en virage, 2–4 paires de pattes articulées IK à 2 segments, 1–3 paires d'yeux lumineux la nuit, mandibules/oreilles animées, crête CTRNN, ressorts secondaires tête/queue, LOD auto), décors 3D déterministes par biome (acacias, sapins, feuillus, palmiers, cactus, rochers) et glissement doux sur berges (`199–233 FPS` dans `Planete3D.unity`, `277/277` tests Rust + `24/24` Unity EditMode).
- **8b.3 — Écologie profonde & émergence permanente (✅ validé) :** flore diversifiée (plantes nourrissantes, pauvres, **toxiques**) + **micro-mémoire associative à règle Delta (DeltaNet)** déclenchée par la surprise ; compromis **carapace/épines vs agilité** + **canal allié / cri local** pour déclencher troupeaux, parades et **chasse en meute** ; gène continu **`terrestre ↔ amphibie ↔ aquatique`** peuplant lacs et rivières + morphologie 3D héritable (0–4 paires de pattes, élancement, cou, queue, segmentation, bouche, teinte, motif).

### Étape 9 — Planète *Cubed Sphere* & faune aérienne (✅ validé)

- **9a — Faune aérienne : Oiseaux & vol 3D (✅ validé) :** gène `vol ∈ [0 ; 1]`, altitude dynamique `hauteur_vol`, franchissement des montagnes/lacs/falaises, vision étendue en altitude, piqué sur proies, compromis portance vs carapace, niche aquatique protégée et endurance de vol (`config/archipel-2x2-9a-oiseaux.toml`).
- **9b — Planète *Cubed Sphere* 6 faces & Planète communautaire 96 îlots (✅ validé) :** topologie fermée à 6 faces `400 × 400` (`Globe 6`, `config/planete-6faces-9b-sphere.toml`, nouveau biome `ocean_archipel`), caméra surface sphérique « Google Earth » avec collision relief réelle, **Planète 96 îlots (`4 × 4 × 6`, bouton `Planète 96`)** avec `4` îlots actifs simulés localement + `92` parcelles verrouillées (`0 %` CPU), textures PBR `512 × 512`, atmosphère Rayleigh, nuages, ciel jour/nuit étoilé, flore par climat et carcasses réalistes ([`Etape-9.md`](Etape-9.md), [`PREUVES-ETAPE-9.md`](PREUVES-ETAPE-9.md)).
- *(Les échanges asynchrones en réseau — ex-9c — sont volontairement reportés à l'**Étape 11** avec le jeu distribuable et le site Web.)*

### Étape 10 — Évolution profonde, complexité des organismes & intelligence croissante *(en cours)*

**Objectif :** franchir un cap qualitatif sur la richesse biologique et cognitive des créatures afin que l'évolution produise des organismes nettement plus complexes, surprenants et intelligents ([`Etape-10.md`](Etape-10.md)).

- **10a — Reproduction sexuée, croisement NEAT & spéciation réelle (✅ implémenté) :** distance génétique déterministe, croisement NEAT des câbles `(source, cible)`, accouplement physique avec partage exact `50/50` du coût énergétique, registre déterministe d'espèces émergentes (`espece_id`), rendu Unity `Coul: Espèce` et configuration `config/archipel-2x2-10a-speciation.toml`.
- **10b — Intelligence & apprentissage au cours de la vie (✅ implémenté) :** neuromodulation émotionnelle des gains CTRNN (`peur`/`faim`/`fatigue`), `camouflage` & chasse à l'affût (`Genome::camouflage`), apprentissage social DeltaNet par observation des alliés (`config/archipel-2x2-10b-cognition.toml`).
- **10c — Complexité anatomique, écologie & télémétrie MODES (✅ implémenté) :** traces olfactives (`GrilleOdeurs` 32×32), venin offensif/défensif (`Genome::venin`), micro-faune légère (`Essaim`), télémétrie passive MODES (`telemetrie.rs` dans `stats.csv`) et checkpoints atomiques toutes les 6 h simulées (`config/archipel-2x2-10c-complet.toml`). *(Reste le grand run complet pour produire `PREUVES-ETAPE-10.md`.)*
- **Démo :** des runs longs montrent une hausse mesurable de la complexité cérébrale, de la diversité morphologique et de vrais comportements intelligents émergents (embuscades, migrations saisonnières coordonnées, adaptation rapide à un nouveau biome).

### Étape 11 — Jeu Genofauna fonctionnel, exécutable distribuable & site Web *(en cours)*

**Objectif :** transformer le laboratoire 3D en un **vrai jeu autonome** agréable à prendre en main par n'importe quel joueur, téléchargeable et accompagné de sa présence Web.

- **Expérience de jeu (✅ premières briques) :** écran d'accueil avec planète 3D vivante en arrière-plan (`Menu` / `Échap`), **sauvegarde / chargement de partie en 1 clic** (`gf_archipel_sauvegarder_populations`, bouton `Sauver` & `Reprendre la sauvegarde`), carnet interactif des espèces + télémétrie MODES temps réel (`Biomes | Espèces | Top 10`), gestion de son domaine sur Planète 96 îlots. *(Reste : tutoriel doux, migration UI hors IMGUI debug.)*
- **Exécutable téléchargeable & distribuable (✅ Windows 64-bit) :** build autonome Windows (`scripts/build_windows.ps1` + `Assets/Editor/BuildGenofauna.cs` → `target/dist/Genofauna-Windows/Genofauna.exe` avec `genofauna_ffi.dll`, `config/`, `genomes/` et `LISEZMOI.txt` embarqués ; données utilisateur dans `AppData/LocalLow/Genofauna`). *(Reste : réglages graphiques/qualité, builds macOS/Linux.)*
- **Site Web Genofauna & échanges asynchrones en réseau (ex-9c) :** page de présentation du projet, galerie vidéo/captures, téléchargement de l'exécutable, **bestiaire communautaire en ligne** (partage/téléchargement de champions `.json`), portail d'attribution des parcelles sur les planètes partagées à 96 îlots, et connexion optionnelle des files d'attente frontalières (`FilePassage` + `ExportCreature` JSON) vers le serveur central Genofauna pour les migrations joueur ↔ joueur.
- **Démo :** un joueur externe télécharge Genofauna depuis le site Web, lance le jeu sur son PC, fait évoluer son domaine et partage ses espèces sur le site.

### Étape 12 — Rencontre en Réalité Virtuelle (VR) avec des champions en solo

**Objectif :** passer « de l'autre côté de l'écran » en entrant physiquement en **VR à échelle humaine** au milieu de quelques champions évolués pour observer leur comportement face à une présence humaine.

- **Sanctuaire VR solo :** scène 3D dédiée (clairière / îlot intime à échelle réelle, OpenXR Unity) dans laquelle on importe un petit groupe de champions (ex. 5 à 15 créatures issues des meilleurs runs : herbivores, oiseaux, meute de prédateurs).
- **L'humain perçu par les créatures :** le joueur VR (tête + mains suivies) est injecté comme entité sensorielle dans le cœur Rust (silhouette, mouvements brusques vs lents, nourriture tenue en main).
- **Comportements & relation individuelle :** émergence de la curiosité, de la distance de fuite, de l'observation prudente, du nourrissage à la main, de la confiance ou de la méfiance mémorisées individuellement par chaque champion.
- **Démo :** casque VR sur la tête, on se tient face à ses champions à taille réelle, on tend de la nourriture, on observe qui fuit, qui approche, qui prévient le groupe et qui finit par faire confiance.

### Étape 13 — Domestication à grande échelle & mondes virtuels

- **Domestication :** sélection de lignées par l'humain, tempérament hérité, lignées sauvages vs adoptées et cohabitation durable entre humains et faune évolutive.
- **Diffusion :** runtime Unity gratuit (`genofauna-core` + kit d'intégration) et catalogue de packs d'espèces prêts à peupler les jeux vidéo et les futurs mondes virtuels.

## 5. Pistes d'améliorations en réserve (actées le 13 décembre 2026)

1. **Correctif CTRNN (✅ validé le 13/12) :** `proba_cable_recurrent = 0.20`, `poids_initial_recurrent_max = 0.25` et insertion de neurone caché à `tau_min` — vérifié sur graines `101–104` (30 h : population `-3,8 % → +2,5 %` vs `7a`, `aride` guéri `-8,9 % → +1,0 %`, `0 %` de boucles mortes) ; modulation de gain légère pilotée par les états internes (`peur`, `fatigue`) gardée en bonus ultérieur.
2. **Grands espaces & géographie vivante (`8b.1`) :** agrandir les îlots (`400 × 400`+ à effectifs constants → fin de l'effet « boîte de Petri », territoires réels et mémoire CTRNN indispensable) + montagnes/cols, lacs, rivières/gués pour la spéciation intra-îlot.
3. **Temps naturel : jour/nuit & saisons asymétriques (`8b.1`) :** cycle jour/nuit créant des niches **diurnes et nocturnes** (gène vision nocturne coûteux + fraîcheur nocturne) et saisons asymétriques (printemps riche / hiver rude).
4. **Flore diverse + mémoire associative DeltaNet (`8b.3`) :** espèces de plantes nourrissantes/pauvres/toxiques et micro-matrice associative (`8 × 8` ou `16 × 16`) à écriture conditionnée par la surprise (apprentissage en un coup lors d'une intoxication ou après migration).
5. **Défenses, chasse en meute & vie aquatique (`8b.3`) :** carapace/épines vs vitesse (proies résistantes incitant à l'attaque à plusieurs) + canal allié / cri local (meutes, troupeaux, bluff), et gène continu `terrestre ↔ amphibie ↔ aquatique` pour peupler lacs et rivières.
6. **Oiseaux (vol 3D), insectes & spéciation sexuée NEAT (`9`–`10`) :** ajout de la 3e dimension physique (vol au-dessus des montagnes/océans), micro-faune légère, et reproduction sexuée à marques d'innovation (NEAT) pour faire émerger de vraies espèces reproductivement isolées entre continents.
