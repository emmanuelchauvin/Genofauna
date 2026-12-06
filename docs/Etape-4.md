# Genofauna — Étape 4 : Visionneuse Unity

Document destiné à l'outil de codage. Version : 6 décembre 2026.
Prérequis : étape 3 terminée (commit `a9331f8`).

## 1. Objectif

Voir ce qui se passe dans le monde. L'atelier enregistre une simulation dans un **fichier de rejeu**, et Unity la rejoue en vue de dessus : créatures, granules, billes, murs. On peut mettre en pause, accélérer, revenir en arrière et cliquer sur une créature pour voir ce qu'elle perçoit et ce qu'elle décide.

**Démo de fin** : on rejoue dans Unity la simulation `config/comparaison.toml`, graine 42, cerveau `braitenberg`. On voit les créatures tourner vers la nourriture, manger, s'affaiblir, mourir et laisser leur carcasse ; en cliquant sur une créature, on voit ses deux yeux s'allumer quand une granule entre dans son champ de vision.

## 2. Préalables (commit séparé)

### 2.1 Unity 6.3 LTS (déjà fait)

Le projet est déjà passé en Unity 6.3 LTS à la clôture de l'étape 3. Vérifier seulement que `docs/DECISIONS.md` note la version exacte et la fermeture de l'écart LTS ; sinon, l'ajouter.

### 2.2 Avertissement quand le réservoir ne suffit pas

Aujourd'hui, si le réservoir ne permet pas de créer toutes les créatures demandées, `Monde::nouveau` en crée moins sans le dire (écart 5.3 de l'étape 3). Corriger :

- `Monde::nouveau` renvoie, en plus du monde, un rapport de démarrage indiquant le nombre de créatures et de granules réellement créées.
- L'atelier affiche un **avertissement** en français si ce nombre est inférieur à la demande, avec l'énergie qui manquerait.
- Ajouter un test.

## 3. Le fichier de rejeu

### 3.1 Principes

- Le rejeu est un **enregistrement**, pas une resimulation : Unity n'exécute aucune règle du monde. Il lit et affiche.
- Le fichier est **autonome** : il contient la configuration complète et la graine, de sorte qu'on sache toujours d'où il vient et qu'on puisse le régénérer.
- Le format est **binaire**, petit-boutiste (little-endian), documenté octet par octet dans `docs/FORMAT-REJEU.md`. Extension : `.gfrj`.
- L'encodage et le décodage vers et depuis des octets sont dans `genofauna-core`, module `rejeu` (sans entrées-sorties : il produit et lit des `Vec<u8>` / `&[u8]`). L'écriture du fichier sur disque est dans l'atelier.
- Le format porte un **numéro de version** dans l'en-tête. Toute évolution du format incrémente ce numéro ; le lecteur refuse proprement une version inconnue.

### 3.2 Contenu

**En-tête** :

- Signature `GFRJ` (4 octets), version du format (u16), version de `genofauna-core` (texte).
- Configuration complète, sérialisée en TOML (texte), et graine.
- Dimensions du monde.
- Fréquence d'enregistrement : une image tous les `k` pas.

**Description des créatures à leur naissance** (événement, voir plus bas) : identifiant, plan du corps (liste des organes avec type, position et orientation locales, rayon), cerveau (type, liste des câbles avec source, cible et poids, biais). À cette étape, toutes les créatures sont identiques, mais l'étape 5 introduira des corps et des cerveaux variés : le format doit déjà les décrire.

**Une image tous les `k` pas**, contenant :

- Le numéro de pas.
- Pour chaque créature vivante : identifiant, position, orientation, énergie disponible, valeurs des entrées du cerveau (perceptions), valeurs des sorties (commandes).
- Pour chaque bille : identifiant, position.
- Les **événements** survenus depuis l'image précédente, dans l'ordre :
  - apparition de granule (identifiant, position, énergie, origine : départ, repousse ou carcasse) ;
  - retrait de granule (identifiant) ;
  - naissance de créature (description complète, voir plus haut) ;
  - repas (créature, granule, énergie) ;
  - mort de créature (identifiant, âge, granules mangées).
- Un résumé : nombre de granules, énergie des granules, des créatures et du réservoir.

**Empreintes de contrôle** : l'empreinte du monde (`Monde::empreinte()`) toutes les 300 images et à la fin.

**Fin de fichier** : un marqueur de fin, le nombre total d'images, l'empreinte finale. Un fichier tronqué (simulation interrompue) doit rester lisible jusqu'à la dernière image complète, avec un avertissement.

Les granules ne sont pas répétées à chaque image : seuls leurs apparitions et retraits sont enregistrés. Le lecteur reconstitue l'ensemble des granules en rejouant les événements.

### 3.3 Atelier

- `run` : nouvelles options `--rejeu chemin.gfrj` et `--rejeu-pas k` (défaut 1, c'est-à-dire une image par pas, 30 images par seconde simulée).
- Nouvelle commande `rejeu-info chemin.gfrj` : affiche l'en-tête, le nombre d'images, la durée simulée, le nombre d'événements par type, la taille du fichier.
- Nouvelle commande `rejeu-verifier chemin.gfrj` : relit la configuration et la graine du fichier, refait la simulation, compare les empreintes de contrôle. Affiche « Rejeu conforme : oui » (code 0) ou le premier point de divergence (code 1). Cette commande garantit que ce qu'on voit dans Unity est bien ce que le monde a calculé.

### 3.4 Taille

Mesurer et noter dans `docs/DECISIONS.md` la taille d'un rejeu de `comparaison.toml` sur 30 000 pas, avec `k = 1`. Si elle dépasse 50 Mo, proposer une solution (quantification des positions, compression) avant de l'appliquer.

## 4. La visionneuse Unity

### 4.1 Organisation

- Nouvelle scène `Visionneuse`, qui devient la première scène du build. La scène `Main` est conservée comme test de fumée du plugin.
- Un lecteur C# du format (`LecteurRejeu.cs`), écrit à partir de `docs/FORMAT-REJEU.md`. Il ne dépend pas du plugin natif : la visionneuse doit fonctionner même sans la DLL.
- Ouverture d'un fichier : un champ texte avec le chemin et un bouton « Ouvrir », qui mémorise le dernier fichier ouvert. Accepter aussi un chemin passé en argument de ligne de commande (`-rejeu chemin.gfrj`).

### 4.2 Affichage

- Caméra orthographique en vue de dessus. Zoom à la molette, déplacement par glisser avec le bouton droit ou du milieu, touche `F` pour recadrer sur tout le monde.
- **Murs** : un contour du monde.
- **Granules** : petits disques verts ; les granules de carcasse dans une teinte différente (brun).
- **Créatures** : un disque de la taille du corps, une marque indiquant l'avant, une couleur selon l'énergie disponible (dégradé du rouge, faible, au bleu, pleine). Les organes sont dessinés à partir du plan du corps : yeux, déplaceurs, bouche.
- **Billes d'essai** : petits disques gris.
- **Morts** : à la mort, la créature disparaît avec un court effet (fondu d'une demi-seconde).
- Affichage efficace : dessiner granules et créatures par instanciation (par exemple `Graphics.RenderMeshInstanced`) plutôt qu'un `GameObject` par entité.

### 4.3 Contrôles de lecture

- Lecture, pause (barre d'espace).
- Vitesse : ×0,25, ×0,5, ×1, ×2, ×4, ×8, ×16, ×32 (temps simulé par seconde réelle).
- Image par image en avant et en arrière (flèches, en pause).
- Une barre de temps cliquable pour aller à n'importe quel moment, avec l'heure simulée et le numéro de pas.
- Pour permettre le retour en arrière sans relire tout le fichier, le lecteur construit au chargement des **instantanés** de l'ensemble des granules toutes les 10 secondes simulées.

### 4.4 Inspection d'une créature

Un clic sur une créature la sélectionne (un clic dans le vide désélectionne). Un panneau affiche :

- identifiant, âge, énergie disponible et énergie du corps, granules mangées ;
- les valeurs des deux yeux et des deux commandes, sous forme de barres ;
- un **schéma du cerveau** : les entrées à gauche, les sorties à droite, les câbles dessinés avec une épaisseur proportionnelle au poids et une couleur selon le signe, chaque neurone coloré selon sa valeur actuelle.

Sur la créature sélectionnée, dans le monde :

- ses **cônes de vision**, dont l'intensité suit la valeur de chaque œil ;
- une **trace** de ses positions des 10 dernières secondes.

Option « suivre » : la caméra reste centrée sur la créature sélectionnée.

### 4.5 Panneau d'ensemble

- Heure simulée, pas, nombre de créatures vivantes, nombre de granules.
- Une petite courbe, sur toute la durée du rejeu, de la population et des trois compartiments d'énergie (granules, créatures, réservoir), avec un curseur à la position courante.

### 4.6 Interface

UI Toolkit de préférence. IMGUI est accepté pour cette étape si c'est nettement plus simple ; noter le choix dans `DECISIONS.md`.

## 5. Tests

**Rust** :

- Aller-retour : encoder puis décoder un rejeu de 1 000 pas redonne exactement les mêmes images et événements.
- Reconstitution : en rejouant les événements de granules depuis le début, le nombre et l'énergie totale des granules à chaque image égalent le résumé enregistré.
- Cohérence avec la simulation : le nombre de morts et de repas dans le rejeu égale les statistiques du monde.
- Fichier tronqué : lisible jusqu'à la dernière image complète, avec un avertissement.
- Version inconnue : refus avec un message clair.
- `rejeu-verifier` : conforme sur un rejeu normal ; détecte une divergence sur un rejeu dont on a modifié la graine dans l'en-tête.

**Unity** (tests en mode édition, Unity Test Framework) :

- Un petit rejeu de référence, produit par l'atelier, est versionné dans `unity/GenofaunaViewer/Assets/Tests/Donnees/petit.gfrj` (quelques centaines de pas, quelques créatures).
- Le lecteur C# lit ce fichier et retrouve le même nombre d'images, de créatures, de morts et de repas que `rejeu-info`.
- Les instantanés de granules redonnent le même ensemble de granules qu'une relecture complète, à plusieurs moments choisis.

## 6. Performances

- Chargement d'un rejeu de `comparaison.toml` sur 30 000 pas : moins de 5 secondes.
- Affichage fluide (au moins 60 images par seconde) avec 1 000 créatures et 3 000 granules, à vitesse ×1 et ×32.
- Mesurer et noter dans `DECISIONS.md`, avec la carte graphique utilisée.

## 7. Documents à mettre à jour

- `docs/FORMAT-REJEU.md` (nouveau) : le format octet par octet, avec sa version.
- `docs/SPEC.md` : section « Étape 4 » (principe du rejeu, ce qu'il contient, rôle de `rejeu-verifier`).
- `docs/GLOSSAIRE.md` : **Rejeu**, **Image** (d'un rejeu), **Événement**, **Instantané**, **Visionneuse**.
- `docs/DECISIONS.md` : choix du format, taille mesurée, choix d'interface, performances.
- `README.md` : options `--rejeu` et `--rejeu-pas`, commandes `rejeu-info` et `rejeu-verifier`, utilisation de la visionneuse.

## 8. Définition de « terminé »

- [ ] Préalable fait dans un commit séparé : avertissement quand le réservoir ne suffit pas ; passage en LTS bien noté dans `DECISIONS.md`.
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` et `cargo test` passent, en local et en CI.
- [ ] Les tests Unity en mode édition passent.
- [ ] `genofauna-lab run --config config/comparaison.toml --pas 30000 --rejeu target/demo.gfrj` produit un rejeu, et `rejeu-verifier target/demo.gfrj` affiche « Rejeu conforme : oui ».
- [ ] Dans Unity, la scène `Visionneuse` ouvre ce rejeu ; lecture, pause, vitesses, image par image, barre de temps et retour en arrière fonctionnent.
- [ ] Le clic sur une créature affiche le panneau d'inspection, le schéma du cerveau, les cônes de vision et la trace.
- [ ] Performances et taille du rejeu notées dans `docs/DECISIONS.md`.
- [ ] Documents mis à jour (FORMAT-REJEU, SPEC, GLOSSAIRE, DECISIONS, README).
- [ ] Rapport de preuves `PREUVES-ETAPE-4.md`, au même format que les précédents, avec des captures d'écran de la visionneuse (vue d'ensemble, créature sélectionnée) et si possible une courte vidéo.

## 9. Hors périmètre

- Branchement direct d'Unity sur la bibliothèque Rust en temps réel (étape 7).
- Rendu 3D, habillage des créatures, animation procédurale (étape 9).
- Génome, évolution, prédateur (étape 5) — mais le format de rejeu doit déjà pouvoir décrire des corps et des cerveaux différents d'une créature à l'autre.
