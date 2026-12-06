# Fiche projet – Genofauna

6 décembre 2026 · Emmanuel

## Vision

Le projet fournit aux mondes virtuels de demain une faune animale low cost, crédible et vivante, reposant sur un mécanisme universel de génome (corps + cerveau). Genofauna est le nom du projet et du moteur ; chaque produit construit dessus portera son propre nom (piste pour le premier : Genebond). Le projet est issu de la refonte du jeu de plateau Génétique.

Les mondes virtuels seront peuplés d'avatars humains, mais aussi d'animaux. Les créatures très intelligentes coûtent cher à faire tourner ; il faudra aussi une foule d'animaux simples, peu coûteux et pourtant surprenants. C'est ce créneau que vise le projet.

Ce que doivent être les créatures :

- **Crédibles** : elles cherchent à manger, explorent, fuient le danger de façon convaincante.
- **Surprenantes** : leurs corps et leurs comportements évoluent, aucune n'est identique.
- **Sauvages ou domestiquées** : une version sauvage qui évolue seule, une version adoptée qui évolue avec l'humain.
- **Capables d'apprendre** : elles s'habituent à l'humain, développent une relation (indifférence, curiosité, frottement façon chat) et acquièrent des compétences.
- **Légères** : chaque animal livré tourne sur un simple processeur, sans grand modèle d'IA.

Cadre personnel : projet passion de fin de carrière et de retraite, sans pression financière, avec l'objectif d'un revenu d'appoint à terme.

## Contexte et marché

Aucun projet repéré ne combine des créatures qui évoluent vraiment et une relation durable avec l'humain : c'est la différence du projet.

| Projet | Ce qu'il fait | Ce qui lui manque |
| --- | --- | --- |
| [The Bibites](https://thebibites.itch.io/the-bibites) | Vie artificielle 2D, cerveaux en réseaux de neurones, énergie, spéciation (depuis 2016) | Corps quasi fixes, pas de relation à l'humain |
| [Species: ALRE](https://store.steampowered.com/app/774541) | Évolution 3D des corps par sélection naturelle, accès anticipé | Pas d'apprentissage pendant la vie, pas de lien avec le joueur |
| [Thrive](https://revolutionarygames.itch.io/thrive/devlog) | Jeu open source de la cellule à l'animal ; stade multicellulaire en cours (2026) | Espèce dirigée par le joueur, pas de faune autonome |
| Applis d'animaux virtuels IA ([exemple](https://play.google.com/store/apps/details?id=com.peppey.aipets&hl=en_US)) | Animaux qui parlent, se souviennent, réagissent | Animaux dessinés à l'avance, aucune évolution |
| [Peridot](<https://en.wikipedia.org/wiki/Peridot_(franchise)>) (Niantic) | Créatures en réalité augmentée pilotées par IA | Fermeture le 31 août 2026, trois ans après sa sortie |
| Creatures (1996) | Petites bêtes avec cerveau qui apprend et biochimie | Corps fixes, technologie datée |

Leçon de Peridot : de jolies créatures ne suffisent pas, la relation doit rester intéressante sur des mois.

Références scientifiques utiles : Karl Sims (corps évolués, 1994), NEAT (cerveaux qui grandissent), Avida et [DISHTINY](https://www.frontiersin.org/articles/10.3389/fevo.2022.750837/full) (multicellularité numérique, non retenue pour l'instant).

## Principes de conception

On part directement du niveau de l'animal, sans chercher à faire émerger la vie depuis la cellule.

### Le corps : un graphe d'organes

Le corps est un arbre d'organes reliés entre eux, à la manière de Karl Sims : tronc, pattes, tête, yeux, mâchoire. La grille hexagonale de Génétique est abandonnée pour le monde, mais ses fonctions restent, sous forme d'organes :

| Fonction | Organe visible | Rôle |
| --- | --- | --- |
| Collecteur | Bouche, racines | Capter l'énergie |
| Générateur | Organe reproducteur | Se reproduire |
| Déplaceur | Pattes, nageoires | Bouger |
| Tueur | Mâchoire, pinces | Attaquer, se nourrir |
| Capteur | Yeux, antennes | Percevoir |

L'apparence trahit les capacités : un humain qui observe la créature comprend ce qu'elle peut faire. Un émetteur de signal (communication) pourra être ajouté si les simulations montrent qu'il manque.

La morphologie est contrainte : symétrie bilatérale imposée, proportions bornées, gabarit d'organes cohérent. L'évolution choisit les organes et leurs paramètres à l'intérieur de ce gabarit ; une animation procédurale (cinématique inverse, ressorts secondaires sur la tête et la queue) rend la démarche organique et expressive. But : des créatures lisibles et attachantes, sans morphologies absurdes ni démarches qui exploitent les failles de la physique.

### Le génome : la recette

Le génome décrit le corps (organes, positions) et le câblage entre capteurs et organes d'action, chaque câble ayant un poids. Une mutation peut ajouter une patte, déplacer un œil ou modifier un câble.

### Le cerveau : petit, réparti, évolutif

- Au départ : réflexes câblés, capteur directement relié à un déplaceur (style véhicules de Braitenberg).
- Des neurones cachés s'ajoutent au fil des mutations, comme dans NEAT : le cerveau grossit seulement quand c'est utile.
- Des états internes (faim, fatigue, peur) changent la réaction à un même stimulus.
- Un apprentissage pendant la vie par plasticité hebbienne neuromodulée : l'évolution règle les règles d'apprentissage elles-mêmes, et des signaux de récompense ou de stress issus des états internes (faim qui baisse, peur qui monte) déclenchent l'apprentissage. Une règle de Hebb pure serait instable et ne distinguerait pas une bonne expérience d'une mauvaise. La créature apprend ainsi en quelques interactions qu'un humain la nourrit ou l'effraie.

### Le monde : énergie limitée, sans joueurs

Le monde tourne seul. L'énergie est rare : bouger, se reproduire et percevoir coûtent ; manger rapporte. Cette tension entre prolifération et effondrement garde le monde vivant.

### La relation à l'humain : trois leviers

1. **Une confiance qui se gagne** : tempérament hérité (peureux, curieux, indifférent), souvenir personnel de chaque humain ; la confiance monte lentement et peut retomber.
2. **La domestication sur plusieurs générations** : l'humain choisit qui se reproduit et façonne sa propre lignée, comme le loup devenu chien. Atout majeur du projet.
3. **Un monde sauvage qui évolue sans toi** : de nouvelles espèces apparaissent pendant l'absence de l'humain.

À éviter : la corvée façon Tamagotchi. La créature accueille l'humain avec plaisir à son retour, elle ne le punit pas d'être parti.

## Architecture technique et coûts

Le principe d'économie : l'évolution coûteuse se fait une fois, en atelier ; chaque animal livré est un petit cerveau léger qui tourne partout.

1. **Atelier d'évolution (hors ligne), séparé de Unity** : un simulateur minimaliste sans rendu, écrit en Rust (comme NOMAD), qui évalue des milliers d'individus en parallèle sur les cœurs du processeur. Rust gère naturellement des corps et des cerveaux de tailles différentes, là où JAX exigerait une structure fixe. La RTX 3090 24 Go reste disponible pour porter plus tard les calculs les plus lourds sur GPU. Une H100 au travail reste une option ponctuelle.
2. **Fichier génome** : chaque espèce retenue est figée dans un fichier (JSON ou binaire) : corps, câblage, poids de départ et règles d'apprentissage.
3. **Runtime léger dans Unity** : Unity sert au rendu, à l'interaction et à l'exécution finale. Le cerveau et les règles du monde, écrits en Rust, sont compilés en bibliothèque native appelée par Unity : le même code tourne dans l'atelier et dans le jeu. Chaque animal fait tourner son petit réseau sur CPU et continue d'apprendre au contact des humains, sans serveur.
4. **Livraison** : à terme, un plugin pour moteurs 3D (Unity d'abord, Unreal ensuite) avec un catalogue d'espèces.

Outils de développement : Unity, piloté en mode MCP par un outil de codage IA (testé fin novembre 2026, concluant). Emmanuel apporte les idées et mène le projet ; le code est écrit par des IA.

Choix volontaires de sobriété : pas de grand modèle de langage dans les créatures, pas de serveur central obligatoire, simulation physique simple au départ.

## Feuille de route

Premier jalon visé : une créature 2D qui marche, mange et fuit d'ici mars 2027. Le développement assisté par IA accélère fortement l'écriture du code, d'où un calendrier resserré d'environ moitié ; restent lents les runs d'évolution, le réglage des paramètres et le jugement humain sur ce qui paraît crédible. Priorité au cœur relationnel : apprentissage et humain dès le printemps-été 2027.

1. **Décembre 2026 – janvier 2027 — Socle** : simulateur 2D sans rendu, visionneuse Unity qui lit un fichier génome, une créature au corps contraint avec réflexes câblés, déplacements simplifiés.
2. **Février – mars 2027 — Jalon 1, évolution** : mutations, sélection par l'énergie, un prédateur ; une espèce qui cherche à manger, fuit et explore de façon convaincante.
3. **Avril – juin 2027 — Vie intérieure** : états internes (faim, peur, fatigue), plasticité neuromodulée, neurones cachés qui s'ajoutent.
4. **Été 2027 — Jalon 2, l'humain** : un avatar qui nourrit ou effraie ; confiance, mémoire de chaque humain, conditionnement en quelques interactions.
5. **Automne 2027 — Domestication** : sélection de lignées par l'humain, version sauvage et version adoptée.
6. **Hiver 2027 – 2028 — Passage en 3D** : rendu Unity 3D, animation procédurale, premières espèces figées en catalogue.
7. **2028 (retraite) — Diffusion** : runtime Unity gratuit, premiers packs d'espèces, premiers clients dans les jeux vidéo actuels.

## Risques et questions ouvertes

Le risque principal est le calendrier des mondes virtuels : personne ne sait s'ils décolleront dans deux ans ou dans dix. Sans pression financière, ce délai devient du temps pour construire.

| Risque | Parade |
| --- | --- |
| Les mondes virtuels tardent | Viser aussi les jeux vidéo actuels, qui ont déjà besoin d'animaux crédibles |
| Trop de temps sur l'évolution des corps, pas assez sur la relation | Morphologie contrainte et déplacements simplifiés dès le départ ; apprentissage et humain avancés au printemps-été 2027 |
| Morphologie trop contrainte : on perd la différence avec Creatures | Laisser l'évolution choisir organes, proportions et câblage à l'intérieur du gabarit |
| Le simulateur et Unity divergent (deux implémentations du même monde) | Même code Rust pour le cerveau et les règles dans l'atelier et dans Unity, tests qui rejouent un même génome dans les deux |
| L'évolution plafonne vite | Laisser le cerveau grossir (neurones cachés), varier l'environnement, ajouter des espèces concurrentes |
| La relation s'essouffle (leçon de Peridot) | Domestication par lignées, monde sauvage changeant, pas de corvée quotidienne |
| Le charme demande du travail manuel (leçon de Creatures) | Soigner à la main les états internes et les animations, l'évolution ne remplace pas ce soin |
| La motivation s'use | Jalons courts et visibles, une démonstration à chaque phase |

Décisions (décembre 2026) :

- **2D d'abord** pour les jalons 1 et 2 ; passage en 3D dans Unity sans changer le cerveau.
- **Déplacements simplifiés** (vitesse, inertie, coût énergétique selon la masse et le nombre de déplaceurs) ; la physique sert seulement à l'animation.
- **Modèle économique, piste retenue** : runtime gratuit ou open source, revenus par des packs d'espèces prêts à l'emploi (forêt, faune extraterrestre, compagnons domestiques).

Questions ouvertes :

- [ ] Nom du premier produit (piste : Genebond ; marques à vérifier à l'INPI, à l'EUIPO, sur Steam et sur l'Asset Store Unity)
- [ ] Format exact du fichier génome partagé entre l'atelier et Unity
