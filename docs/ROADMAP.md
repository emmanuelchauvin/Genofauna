# Genofauna — Feuille de route

Version : 6 décembre 2026
Porteur : Emmanuel (idées, pilotage) — code écrit par des outils de codage IA

## 1. Rappel du projet

Genofauna est un moteur de faune virtuelle évolutive : des créatures crédibles, surprenantes et peu coûteuses, destinées aux jeux vidéo puis aux mondes virtuels. Chaque créature est décrite par un génome (corps + cerveau). Les espèces sont créées par évolution dans un atelier hors ligne, puis livrées sous forme de petits cerveaux légers qui continuent d'apprendre au contact des humains.

Architecture retenue :

- **Atelier d'évolution** : simulateur 2D sans rendu, écrit en Rust, qui fait tourner l'évolution en accéléré sur CPU.
- **Cœur partagé** : le génome, le cerveau et les règles du monde sont écrits une seule fois en Rust, puis compilés en bibliothèque native appelée par Unity. Le même code tourne dans l'atelier et dans le jeu.
- **Unity** : rendu, interaction avec l'humain, exécution finale.

## 2. Principes de travail

1. **Une démo visible à la fin de chaque étape.** On ne passe pas à l'étape suivante sans une démo qui marche.
2. **Déterminisme.** Chaque simulation part d'une graine aléatoire fixe. Une même graine donne exactement le même résultat, pour pouvoir rejouer un comportement étonnant.
3. **Mesurer dès le départ.** Vitesse de simulation, population, énergie moyenne, taille des cerveaux : tout est enregistré.
4. **Simplicité d'abord.** 2D, déplacements simplifiés, corps contraints, reproduction asexuée. La complexité arrive seulement quand une limite est démontrée.
5. **Priorité au cœur relationnel.** L'apprentissage et la relation à l'humain font la différence du projet : ils arrivent dès le printemps-été 2027.

## 3. Vue d'ensemble

| Période | Étape | Démo de fin |
| --- | --- | --- |
| Déc. 2026 | 1. Fondations | Le projet compile, Unity charge la bibliothèque Rust |
| Déc. 2026 – janv. 2027 | 2. Monde 2D minimal | Un monde avec nourriture et énergie qui tourne seul |
| Janv. 2027 | 3. Créature faite à la main | Une créature câblée à la main va vers la nourriture |
| Janv. 2027 | 4. Visionneuse Unity | On regarde une partie enregistrée dans Unity |
| Févr. – mars 2027 | 5. Évolution et prédateur | **Jalon 1** : une espèce qui mange, fuit et explore sans avoir été programmée pour |
| Avr. – juin 2027 | 6. Vie intérieure | États internes et apprentissage pendant la vie |
| Été 2027 | 7. L'humain | **Jalon 2** : des créatures qui apprennent à faire confiance ou à se méfier |
| Automne 2027 | 8. Domestication | L'humain croise et sélectionne ses propres lignées |
| Hiver 2027 – 2028 | 9. Passage en 3D | Rendu 3D, animation procédurale, premières espèces en catalogue |
| 2028 | 10. Diffusion | Runtime Unity gratuit, premiers packs d'espèces |

## 4. Détail des étapes jusqu'au jalon 1

### Étape 1 — Fondations (1 à 2 semaines)

**Objectif** : poser une structure propre que l'outil de codage pourra faire grandir sans se perdre.

- Dépôt Git unique contenant l'espace de travail Rust et le projet Unity.
- Espace de travail Rust en trois crates :
  - `genofauna-core` : génome, cerveau, règles du monde (bibliothèque pure, sans entrées-sorties).
  - `genofauna-lab` : l'atelier, exécutable en ligne de commande qui lance les simulations.
  - `genofauna-ffi` : le pont vers Unity (bibliothèque native à interface C).
- Projet Unity vide qui charge la bibliothèque native et affiche sa version.
- Documents de référence : spécifications du monde, glossaire, conventions de code.

**Démo** : `cargo test` passe, l'atelier affiche sa version, Unity affiche la version lue dans la bibliothèque Rust.

Détail complet : voir `Etape-1.md`.

### Étape 2 — Monde 2D minimal (1 semaine)

**Objectif** : un monde qui tourne seul, sans créatures intelligentes.

- Plan 2D continu, fermé par des murs, de taille configurable.
- Nourriture : des granules qui apparaissent et repoussent lentement, selon un débit configurable. La quantité totale d'énergie dans le monde est limitée.
- Physique simplifiée : position, vitesse, orientation, inertie, frottement. Pas de moteur physique.
- Collisions simples par cercles.
- Pas de temps fixe (par exemple 1/30 de seconde simulé).
- Recherche de voisins efficace (grille spatiale) pour que la perception reste rapide avec des centaines d'entités.
- Fichier de configuration (TOML) pour tous les paramètres du monde.

**Démo** : l'atelier fait tourner 100 000 pas de simulation et affiche des statistiques (nourriture totale, vitesse en pas par seconde).

**Critères** : simulation déterministe (même graine, même résultat), vitesse mesurée et notée.

### Étape 3 — Créature faite à la main (1 semaine)

**Objectif** : valider le monde et les règles avant toute évolution.

- Une créature au corps fixe : un tronc, deux yeux (gauche et droit), deux déplaceurs (gauche et droit), une bouche.
- Les yeux perçoivent la nourriture dans un cône ; chaque œil renvoie une intensité selon la distance et l'angle.
- Les déplaceurs produisent une poussée ; la différence entre gauche et droite fait tourner la créature.
- Cerveau câblé à la main, façon véhicule de Braitenberg : œil gauche vers déplaceur droit, œil droit vers déplaceur gauche.
- Énergie : bouger coûte, manger rapporte, la créature meurt à zéro.

**Démo** : la créature se dirige vers la nourriture et survit nettement plus longtemps qu'une créature au hasard.

**Critère** : si une créature câblée à la main n'arrive pas à se nourrir, on corrige le monde avant d'aller plus loin.

### Étape 4 — Visionneuse Unity (1 semaine)

**Objectif** : voir ce qui se passe.

- L'atelier enregistre une partie dans un fichier de rejeu (positions, orientations, énergie, événements : naissance, mort, repas).
- Unity lit ce fichier et rejoue la partie en vue de dessus : créatures, nourriture, murs.
- Commandes : lecture, pause, vitesse ×1 à ×32, avance image par image, clic sur une créature pour voir son énergie et son cerveau.
- Le branchement direct d'Unity sur la bibliothèque Rust en temps réel viendra plus tard (étape 7).

**Démo** : on rejoue dans Unity la partie de l'étape 3.

### Étape 5 — Évolution, puis prédateur (4 à 5 semaines)

**Objectif** : laisser l'évolution trouver seule des comportements crédibles. **Jalon 1.**

Génome (version 1) :

- Corps : morphologie contrainte, symétrie bilatérale imposée. Le génome choisit le nombre et la position des yeux et des déplaceurs, la taille du tronc, la taille de la bouche, dans des bornes fixées.
- Cerveau : liste de neurones (capteurs, cachés, actions) et de câbles pondérés. Les entrées et sorties découlent du corps : ajouter un œil ajoute une entrée.
- Inspiration NEAT, sans bibliothèque externe : départ minimal (capteurs reliés directement aux actions), puis mutations de croissance.

Mutations :

- Modifier un poids (petite perturbation).
- Ajouter un câble entre deux neurones existants.
- Insérer un neurone au milieu d'un câble existant.
- Ajouter ou retirer un organe, dans les bornes du gabarit.
- Modifier un paramètre du corps.

Reproduction :

- Asexuée : quand une créature dépasse un seuil d'énergie, elle donne naissance à un petit muté et lui transmet une partie de son énergie.
- Pas de score explicite : est sélectionné ce qui survit et se reproduit dans le monde.
- Le croisement entre deux créatures est reporté à l'étape 8 (domestication).

Prédateur :

- Une seconde espèce dont la bouche ne mange que les créatures de la première espèce.
- Les créatures perçoivent la différence entre nourriture, proie et prédateur (canaux de perception séparés).

Mesures enregistrées en continu :

- Population par espèce, énergie moyenne, âge moyen au décès.
- Taille moyenne des cerveaux (neurones, câbles), nombre d'organes.
- Arbre de parenté (au minimum, l'identifiant du parent de chaque créature).

Garde-fous :

- Population minimale : si une espèce s'éteint, on réensemence à partir des meilleurs génomes sauvegardés.
- Sauvegarde régulière de l'état complet de la simulation.

**Démo du jalon 1** : à partir de créatures sans comportement utile, l'évolution produit en quelques heures de calcul une espèce qui cherche la nourriture, fuit le prédateur et explore, visible dans la visionneuse Unity.

Découpage réel (décembre 2026) : **5a** évolution sans prédateur (close) ; **5b** prédation émergente (close : les proies apprennent à fuir, mais proies et prédateurs ne coexistent pas dans un monde homogène) ; **5c** « Climat et refuges », pour que la coexistence devienne possible : d'abord un gradient nord-sud de nourriture seul, puis, si besoin, un coût du froid ou des obstacles.

## 5. Étapes suivantes (résumé)

### Étape 6 — Vie intérieure (avril – juin 2027)

- États internes : faim, peur, fatigue. Ils deviennent des entrées du cerveau et modulent les réactions.
- Apprentissage pendant la vie par plasticité hebbienne neuromodulée : l'évolution règle les règles d'apprentissage ; des signaux de récompense (faim qui baisse) ou de stress (peur qui monte) déclenchent l'apprentissage.
- Environnement variable (nourriture qui change de place) pour récompenser la capacité à apprendre.

### Étape 7 — L'humain (été 2027) — Jalon 2

- Branchement direct d'Unity sur la bibliothèque Rust : la simulation tourne en temps réel dans Unity.
- Un avatar humain contrôlé par le joueur, qui peut nourrir ou effrayer.
- Confiance et mémoire de chaque humain ; tempérament hérité (peureux, curieux, indifférent).
- **Démo du jalon 2** : une créature apprend en quelques interactions qu'un humain la nourrit et vient vers lui ; une autre, effrayée, l'évite.

### Étape 8 — Domestication (automne 2027)

- L'humain choisit quelles créatures se reproduisent.
- Croisement entre deux créatures, avec alignement des génomes à la manière de NEAT.
- Version sauvage (évolue seule) et version adoptée (évolue avec l'humain).

### Étape 9 — Passage en 3D (hiver 2027 – 2028)

- Rendu Unity 3D, le cerveau reste identique.
- Habillage des organes : déplaceurs en pattes, capteurs en yeux ou antennes, bouche en mâchoire.
- Animation procédurale (cinématique inverse, ressorts secondaires).
- Premières espèces figées en catalogue.

### Étape 10 — Diffusion (2028)

- Runtime Unity gratuit ou open source.
- Packs d'espèces prêts à l'emploi (forêt, faune extraterrestre, compagnons domestiques).
- Premier produit grand public sous son propre nom (piste : Genebond).

## 6. Questions ouvertes

- Nom du premier produit (piste : Genebond ; marques à vérifier).
- Format exact du fichier génome partagé entre l'atelier et Unity.
- Format du fichier de rejeu : JSON au départ, binaire si les fichiers deviennent trop gros.
