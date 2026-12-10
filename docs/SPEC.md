# Genofauna — Spécifications du monde

Principes qui guident les étapes 2 à 5. Toute modification de ces principes est notée dans `DECISIONS.md`.

## Principes

1. **Monde 2D continu**, fermé par des murs, avec un pas de temps fixe.
2. **Déplacements simplifiés** : position, vitesse, orientation, inertie, frottement ; pas de moteur physique.
3. **Énergie totale limitée** dans le monde ; la nourriture repousse lentement.
4. **Corps à morphologie contrainte**, symétrie bilatérale imposée.
5. **Cerveau minimal au départ**, qui grandit par mutations (inspiration NEAT, implémentation maison).
6. **Reproduction asexuée** au départ ; pas de score explicite, la sélection vient de la survie dans le monde.
7. **Déterminisme total** : même graine, même configuration, même résultat.
8. **Le cœur Rust est la seule source de vérité des règles** ; Unity ne réimplémente jamais une règle du monde.

## Étape 2 — Monde 2D minimal

Référence détaillée : `docs/Etape-2.md`.

### Unités et repère

- Distances en **unités de monde** (u) ; temps en **secondes simulées** ; un pas dure `pas_de_temps` (1/30 s par défaut).
- Angles en **radians**, 0 = vers +x, sens trigonométrique ; orientation ramenée dans [0, 2π).
- Origine en bas à gauche ; le monde couvre `[0, largeur] × [0, hauteur]`.
- Flottants `f32` partout dans la simulation.

### Entités

- Chaque entité a un identifiant `u64` unique, attribué dans l'ordre de création à partir de **1** et jamais réutilisé (0 est réservé au générateur aléatoire du monde).
- Les entités sont stockées dans des listes triées par identifiant, sans `HashMap`.
- **Granules** : immobiles (position, rayon `rayon_granule`, énergie `energie_par_granule`). Elles ne bloquent pas les corps.
- **Billes d'essai** : corps mobiles de rayon 1 et de masse 1, sans cerveau. À chaque pas, chacune reçoit une force aléatoire (direction uniforme, intensité uniforme dans [0, 5]), tirée avec son propre générateur `rng::deriver(graine, identifiant)`. Elles ne consomment ni ne produisent d'énergie.

### Physique (corps physique)

Intégration d'Euler semi-implicite, pour `dt = pas_de_temps` :

1. `vitesse += force / masse × dt`
2. `vitesse ×= max(0, 1 − frottement × dt)`
3. `position += vitesse × dt`
4. Même chose en rotation, avec `couple`, `vitesse_angulaire`, `frottement_angulaire` et le moment d'inertie `masse × rayon² / 2`.
5. Remise à zéro de `force` et `couple`.

### Collisions

- **Murs** : un corps qui dépasse est replacé contre le mur (en tenant compte de son rayon) ; sa vitesse perpendiculaire au mur est inversée et multipliée par `restitution_murs`.
- **Corps contre corps** : disques. Les corps qui se chevauchent sont séparés en proportion inverse de leur masse, et la vitesse relative qui les rapproche est annulée (choc mou, quantité de mouvement conservée). Chaque paire est traitée une seule fois, dans l'ordre croissant des identifiants, en ne considérant que les paires trouvées par la grille spatiale (jamais une double boucle sur tous les corps).

### Nourriture et budget d'énergie

- L'énergie est comptée en **millièmes entiers** (`Energie`, 1 unité = 1 000) : les transferts sont exacts. La configuration reste décimale et est convertie à la création du monde (arrondi au millième le plus proche).
- Au démarrage, le **réservoir** contient `energie_totale_max`. Chaque granule prend son énergie dans le réservoir ; une granule retirée la lui rend. Granules + réservoir = `energie_totale_max`, exactement (à l'étape 3, les créatures forment un troisième compartiment).
- Démarrage : `granules_initiales` granules, tant que le réservoir le permet.
- Repousse : un accumulateur reçoit `debit_nourriture × dt` à chaque pas ; tant qu'il atteint 1 et que le réservoir contient `energie_par_granule`, une granule naît et l'accumulateur perd 1. Si le réservoir ne suffit pas ou qu'aucune place n'est trouvée, l'accumulateur est plafonné à 1 (pas de rafale de repousse plus tard).
- Position : uniforme dans le monde (sauf gradient nord-sud, étape 5c), à `rayon_granule` des murs, hors des obstacles des fourrés (étape 5c), sans chevaucher une autre granule (1 tirage + 10 nouveaux tirages au plus ; sinon la repousse s'arrête pour ce pas).
- **Retraits groupés** : une granule retirée pendant un pas est marquée et sort aussitôt de la grille ; les `Vec` sont compactés une seule fois, en fin de pas, en gardant l'ordre des identifiants. `retirer_granule(id)`, appelé entre deux pas, rend l'énergie au réservoir et compacte aussitôt.

### Ordre d'un pas

`Monde::pas()` exécute toujours, dans cet ordre :

1. Repousse de la nourriture.
2. Forces (billes d'essai ; plus tard, les créatures).
3. Intégration des corps.
4. Collisions avec les murs.
5. Reconstruction de la grille des corps mobiles.
6. Collisions entre corps.
7. Retraits groupés (compactage des `Vec`).
8. Incrément du compteur de pas.

### Empreinte

`Monde::empreinte()` résume tout l'état du monde (FNV-1a 64 bits sur les octets des champs, flottants bit pour bit, entités parcourues par identifiant, position des générateurs aléatoires). Deux mondes de même graine et de même configuration ont la même empreinte après le même nombre de pas, sur la même machine.

## Étape 3 — Créature faite à la main

Référence détaillée : `docs/Etape-3.md`. Cette section remplace, là où elles diffèrent, les règles de l'étape 2 (en particulier l'ordre d'un pas).

### Cycle fermé de l'énergie

L'énergie totale du monde est constante. Elle se répartit entre trois compartiments : **les granules**, **les créatures** et **le réservoir** (l'énergie libre, pas encore repoussée). Tout est compté en millièmes entiers (`Energie`).

- **Naître** (démarrage) : une créature prend dans le réservoir son énergie de réserve (`energie_initiale`) et l'énergie de son corps (`energie_corps`). Sans assez d'énergie au réservoir, elle ne naît pas.
- **Repousse** : une granule ne naît que si le réservoir contient `energie_par_granule` ; elle la lui prend.
- **Manger** : l'énergie passe de la granule à la réserve de la créature.
- **Dépenser** : l'énergie passe de la réserve de la créature au réservoir.
- **Mourir** : quand sa réserve tombe à zéro. L'énergie qu'elle porte encore (réserve + corps) devient une carcasse ; le reliquat retourne au réservoir.

**Invariant** : à chaque pas, `granules + créatures (réserve + corps) + réservoir == energie_totale_max`, exactement. Au démarrage, le réservoir contient `energie_totale_max` ; on crée d'abord les créatures, puis les granules initiales, puis les billes d'essai.

**Énergie du corps** (`energie_corps`, 20 par défaut) : la réserve étant nulle à la mort, la carcasse serait toujours vide. Le corps immobilise donc une énergie qui n'est jamais dépensée et qui devient la carcasse.

### Corps

Corps fixe, symétrique, décrit par des **données** (`PlanCorps` : liste d'organes avec type, position et orientation dans le repère de la créature ; avant = +x local, gauche = +y local) :

- **Tronc** : un corps physique de rayon `rayon` et de masse `masse`.
- **Deux yeux**, au centre, orientés à `+angle_oeil` (gauche) puis `−angle_oeil` (droit).
- **Deux déplaceurs**, en `(0, +rayon)` (gauche) puis `(0, −rayon)` (droit), poussant vers l'avant.
- **Une bouche** en `(rayon, 0)`, de rayon de capture `rayon_granule + 0,3`.

L'ordre des organes dans la liste fixe l'ordre des entrées (yeux) et des sorties (déplaceurs) du cerveau.

### Perception

Pour un œil de position `p` et de direction `d` (repère du monde), et pour chaque granule trouvée par la grille dans la portée :

- `proximite = 1 − distance / portee_oeil` (0 au-delà de la portée) ;
- `alignement = 1 − |angle relatif à d| / demi_angle_oeil` (0 hors du cône ; angle ramené dans [−π, π]).

L'intensité de l'œil est le **maximum** de `proximite × alignement`, dans [0, 1]. Les entrées sont rangées par **canaux** : entrée n° `œil × nombre de canaux + canal`. Un seul canal à l'étape 3 : la nourriture.

### Cerveau

Neurones d'entrée (un par œil et par canal), neurones de sortie (un par déplaceur), câbles `(source, cible, poids)`, un biais par sortie. Numérotation : entrées, puis sorties (puis, plus tard, neurones cachés). `sortie = borner(biais + Σ poids × entrée, 0, 1)`.

- **braitenberg** : œil gauche → déplaceur droit, œil droit → déplaceur gauche, poids 1, biais 0,3.
- **hasard** : chaque déplaceur reçoit à chaque pas une commande uniforme dans [0, 1), tirée avec `rng::deriver(graine, identifiant)`.
- **immobile** : aucun câble, biais nuls ; commandes nulles.

### Mouvement

Chaque déplaceur de commande `c` pousse dans sa direction locale avec l'intensité `c × force_deplaceur` ; la poussée, tournée dans le repère du monde, s'ajoute à la force du corps, et `position × poussée` (produit vectoriel, repère local) s'ajoute au couple. Pour le corps fixe : force `(c_g + c_d) × F` vers l'avant, couple `(c_d − c_g) × F × rayon` (positif = vers la gauche). Le reste réutilise la physique de l'étape 2 ; créatures et billes se heurtent entre elles.

### Repas

Créatures par identifiant croissant ; chacune mange, par identifiant croissant, les granules dont le centre est dans le rayon de capture d'une bouche, tant que sa réserve est sous `energie_max`. Une granule mangée est aussitôt marquée et sortie de la grille : elle ne peut pas être mangée deux fois.

### Dépenses et mort

- Dépense par pas : `(cout_base + cout_deplaceur × Σ commandes + cout_oeil × nombre d'yeux) × dt`, convertie en millièmes (arrondi au plus proche), prélevée au plus sur la réserve, versée au réservoir. L'âge (en pas) augmente de 1.
- Réserve à zéro : la créature meurt. **Carcasse** : l'énergie qu'elle porte (réserve + corps) devient des granules d'`energie_par_granule`, tirées avec le générateur du monde uniformément dans un disque de rayon `3 × rayon` centré sur le corps, avec les règles de la repousse (à `rayon_granule` des murs, sans chevauchement, 1 + 10 tirages). Le reliquat (moins d'une granule, ou faute de place) retourne au réservoir.
- Statistiques cumulées : morts, somme des âges à la mort, granules mangées, granules de carcasse.

### Ordre d'un pas

`Monde::pas()` exécute toujours, dans cet ordre :

1. Repousse de la nourriture (depuis le réservoir).
2. Perception des créatures.
3. Évaluation des cerveaux.
4. Forces : déplaceurs des créatures, poussée aléatoire des billes.
5. Intégration des corps.
6. Collisions avec les murs.
7. Reconstruction de la grille des corps mobiles (créatures et billes).
8. Collisions entre corps (tous les corps par identifiant croissant).
9. Repas.
10. Dépenses énergétiques.
11. Morts et carcasses.
12. Retraits groupés (compactage des `Vec` de granules et de créatures).
13. Incrément du compteur de pas.

### Empreinte

L'empreinte couvre aussi les créatures (corps complet, réserve, énergie du corps, âge, compteurs, dernières commandes, position dans le flux de leur générateur) et les cumuls.

## Étape 4 — Visionneuse Unity

### Fichier de rejeu

La visionneuse ne simule rien : elle rejoue un **fichier de rejeu** (`.gfrj`) écrit par l'atelier (`run --rejeu fichier.gfrj [--rejeu-pas k]`). Format détaillé : `docs/FORMAT-REJEU.md`.

- **Journal d'événements.** Un monde créé par `Monde::nouveau_journalise` note ses événements :
  - apparition de granule (origine : départ, repousse ou carcasse) ;
  - retrait de granule ;
  - naissance (description complète : organes et cerveau) ;
  - repas, toujours suivi du retrait de la granule mangée ;
  - mort, suivie des granules de la carcasse.

  Le journal n'influence ni la simulation ni l'empreinte. Un monde ordinaire (`Monde::nouveau`) n'en tient pas.
- **Images.** L'image 0 contient l'état de départ et les événements du démarrage. Ensuite, une image est écrite tous les k pas, plus une dernière au pas final.

  Une image contient :
  - l'état des créatures (position, orientation, réserve, entrées et sorties du cerveau) ;
  - l'état des billes ;
  - les événements depuis l'image précédente ;
  - un résumé : nombre et énergie des granules, énergie des créatures, réservoir.

  Les granules ne sont pas répétées dans chaque image : on les reconstitue en rejouant les événements.
- **Contrôle.** Une empreinte de contrôle est écrite toutes les 300 images, plus l'empreinte finale. `rejeu-verifier` relit la configuration TOML et la graine de l'en-tête, refait la simulation sans journal et compare les empreintes.

### Visionneuse

- **Lecture seule.** La visionneuse Unity lit le rejeu avec son propre lecteur C# (`LecteurRejeu.cs`, d'après `docs/FORMAT-REJEU.md`) et n'exécute aucune règle du monde.
- **Granules.** Au chargement, elle précalcule un **instantané** de l'ensemble des granules toutes les 10 s simulées. Pour afficher une image, elle part de l'instantané précédent et rejoue les apparitions et retraits jusqu'à l'image voulue.
- **Créatures.** Elle précalcule aussi, pour chaque créature, son pas de naissance, son pas de mort et les pas de ses repas, d'où son âge et ses granules mangées à tout instant. Entre deux images, positions et orientations sont interpolées (affichage seulement).
- **Rendu.** Tout le monde est dessiné dans un seul maillage coloré par sommet, reconstruit à chaque image affichée (pas un objet Unity par entité). Une créature morte s'efface en 0,5 s simulée.

## Étape 5a — Évolution

Le détail des bornes, des probabilités et des valeurs par défaut est dans `docs/Etape-5a.md` (§3 à §6) ; ce qui suit décrit les règles telles qu'elles sont codées.

### Génome

- Le **génome** (`Genome`, module `genome`) est une donnée sérialisable et versionnée (version 1, JSON dans l'atelier) : rayon, 1 à 3 **paires** d'yeux (`angle`, `demi_angle`, `portee`), une paire de déplaceurs (`force`), biais des deux sorties, neurones cachés (identifiant stable, biais), câbles `(source, cible, poids, actif)`, prochain identifiant libre. Symétrie bilatérale : chaque paire donne un organe gauche et un organe droit.
- `Genome::valider()` vérifie les bornes, l'absence de cycle et la cohérence des références ; un génome invalide n'est jamais construit.
- Traduction en créature : ordre des organes (pour chaque paire d'yeux, œil gauche puis droit ; déplaceur gauche, déplaceur droit ; bouche). Entrées du cerveau dans l'ordre des yeux ; sorties dans l'ordre des déplaceurs ; cachés ensuite.
- Génomes fournis : `braitenberg` et `immobile` (corps de l'étape 3, paramètres de `[creatures]`) et le **génome de départ** (corps de l'étape 3, aucun câble, biais des sorties tirés dans `[0 ; 0,5]`).
- Une créature de l'étape 3 est construite depuis le génome `braitenberg` (ou `immobile`) : les empreintes des étapes 3 et 4 sont inchangées.

### Prix du corps et du cerveau

Avec `f = (rayon / rayon_ref)²` (`rayon_ref`, `masse_ref`, `energie_corps` : valeurs de `[creatures]`) :

- masse `masse_ref × f`, énergie du corps `energie_corps × f`, métabolisme `cout_base × f` ;
- œil : `cout_oeil × (portee / portee_oeil) × (demi_angle / demi_angle_oeil)` ;
- déplaceur : `cout_deplaceur × force × commande` ;
- cerveau : `cout_neurone` par neurone caché et `cout_cable` par câble actif, par seconde, **seulement quand l'évolution est active** (sinon le câblage de Braitenberg coûterait plus qu'à l'étape 3). Les comparaisons (`comparer`, `meilleur`) jugent donc les génomes sans prix du cerveau, comme Braitenberg.

Dépense par pas : `(cout_corps + cout_deplaceur × Σ force × commande + cout_yeux + cout_cerveau) × dt`, en millièmes, comme à l'étape 3.

### Cerveau

Le cerveau généralisé évalue, dans un ordre topologique calculé à la construction, chaque neurone hors entrées : `biais + Σ poids × valeur` (câbles actifs entrants, dans l'ordre de la liste), puis `tanh` pour un caché et bornage `[0, 1]` pour une sortie. Sans caché, c'est exactement le calcul de l'étape 3.

### Mutations

À chaque naissance par reproduction, le génome du parent est copié puis muté avec le générateur du **petit** (`rng::deriver(graine, identifiant du petit)`), dans cet ordre fixe : (1) gènes du corps (rayon, puis angle, demi-angle et portée de chaque paire d'yeux, force des déplaceurs), perturbés puis bornés ; (2) pour chaque câble, perturber puis remplacer son poids ; (3) biais des sorties puis des cachés ; (4) ajouter une paire d'yeux, sans câble ; (5) retirer une paire d'yeux, avec ses entrées et ses câbles ; (6) ajouter un câble (jusqu'à 20 essais de paires non reliées, sans cycle) ; (7) désactiver un câble ; (8) insérer un neurone (`a → n` poids 1, `n → b` poids `w`, ancien câble désactivé). Les valeurs d'abord, la structure ensuite. Le bruit gaussien vient du module `rng` (méthode de Box-Muller).

### Reproduction, plancher, archive

Quand `[evolution] actif = true`, `population_initiale` créatures naissent avec le génome de départ (`creatures.nombre` et `creatures.cerveau` sont ignorés), et deux étapes s'ajoutent à la fin du pas (avant l'incrément du compteur) :

13. **Reproduction** : par identifiant croissant, une créature dont la réserve atteint `seuil_reproduction`, dont l'âge atteint `age_min_reproduction`, alors que la population est sous `population_max`, donne naissance à un petit. Le parent paie tout : l'énergie initiale et l'énergie du corps du petit passent au petit, `cout_reproduction` va au réservoir ; s'il ne peut pas payer, il attend. Il attend aussi tant qu'il ne lui resterait pas au moins `reserve_apres_naissance` (étape 5c, réglage R1 ; 0 par défaut, sans effet). Un juvénile (étape 5c, croissance) ne se reproduit pas. Le petit naît derrière le parent (borné aux murs), même orientation, nouvel identifiant, `parent`, `generation + 1`, même `fondateur` ; il ne se reproduit pas pendant ce pas.
14. **Plancher** : tant que la population est sous `population_min` et que le réservoir le permet, une créature naît par **réensemencement**, à une place tirée au hasard, avec un génome tiré dans l'archive (sinon le génome de départ), non muté ; elle est son propre fondateur. Chaque réensemencement est compté.

**Archive** : à chaque mort, le génome entre dans l'archive s'il fait partie des 50 meilleurs selon (descendants directs décroissants, identifiant croissant).

Le cycle fermé de l'énergie tient exactement, naissances et réensemencements compris.

### Atelier

- `evoluer` : N répliques (graines 1 à N) en parallèle, chacune dans `replique-<graine>/` : `stats.csv` (une ligne toutes les 60 s simulées), `population-<heure>.json`, `archive-final.json`, `population-final.json`, et des **fenêtres de rejeu** (2 min au début de chaque heure, 5 min à la fin). Les fichiers d'une réplique ne dépendent pas du nombre de répliques lancées.
- `meilleur` : juge chaque génome distinct de la population finale et de l'archive en 20 clones sans reproduction, dans le monde de comparaison, sur plusieurs graines, et garde celui qui vit le plus longtemps en moyenne.
- `comparer --genome` : ajoute une ligne par génome (20 clones, monde de comparaison) au tableau des cerveaux.

### Rejeu

Format version 2 (`docs/FORMAT-REJEU.md`) : paramètres de chaque organe, neurones cachés et câbles inactifs, lignée (parent, génération, fondateur, descendants), en-tête avec `pas_debut` pour les fenêtres. La visionneuse range les cachés par profondeur, dessine les câbles inactifs en pointillé, colore les créatures par énergie ou par lignée et recalcule, pour l'affichage seulement, la valeur des neurones cachés.

## Étape 5b — Mâchoire (prédation émergente)

Le détail des valeurs par défaut est dans `docs/Etape-5b.md` (§3 à §5) ; ce qui suit décrit les règles telles qu'elles sont codées. Tout est gouverné par la section `[predation]` (`actif = false` par défaut) : sans elle, le monde est exactement celui de l'étape 5a (mêmes empreintes).

### Gènes

- Génome en version 2 (la version 1 se lit : mâchoire absente, régime 0). Deux gènes s'ajoutent : `machoire` (absente, ou une taille dans `[0,2 ; 1]`) et `regime` (dans `[0 ; 1]`, 0 = herbivore pur, 1 = carnivore pur).
- **Classe**, pour les statistiques seulement : herbivore (pas de mâchoire, ou régime < 0,3), omnivore (mâchoire et 0,3 ≤ régime < 0,7), carnivore (mâchoire et régime ≥ 0,7).
- Prix : la mâchoire coûte `cout_machoire × taille` par seconde, ajouté aux dépenses ; avec la prédation, le coût de chaque œil est multiplié par `1 + cout_canal × 2` (deux canaux de plus).

### Perception

Avec la prédation, chaque œil a trois canaux, dans cet ordre : nourriture, **petite créature**, **danger** ; l'entrée de l'œil `k`, canal `c`, est le neurone `k × 3 + c` (sans prédation, un seul canal, comme avant). Même formule d'intensité que pour la nourriture (proximité × alignement), sur les créatures voisines (grille des corps), jamais soi-même :

Avec `rapport_taille_max` = 0,8 (défaut depuis le 2026-12-08), une créature de même taille n'est ni une proie ni un danger.

- petite créature : toute créature de rayon ≤ `mon rayon × rapport_taille_max` (une créature qu'on pourrait mordre) ;
- danger : une créature **armée** (avec mâchoire) telle que `mon rayon ≤ son rayon × rapport_taille_max` (une créature qui pourrait me mordre).

Avec `epargner_sa_lignee` (étape 5c, reconnaître les siens), une créature de sa propre lignée n'est ni l'une ni l'autre.

Les positions vues sont celles du début de la perception (copie triée par identifiant).

### Digestion

Au repas, une granule d'énergie `E` donne `E × (1 − regime)` à la créature (sans dépasser `energie_max`, comme avant) ; le reste va au réservoir. **Charognes** (`carcasse_comme_viande`, vrai par défaut depuis le 2026-12-08) : une granule de carcasse donne `E × ((1 − regime) + regime × rendement_predation)` ; un herbivore pur en tire autant qu'avant.

### Morsure (étape 9 bis, après les repas)

Par identifiant croissant, chaque créature vivante qui a une mâchoire mord. Le point de la mâchoire est à l'avant du corps (à un rayon du centre). Une victime est une autre créature vivante dont le disque touche le disque de portée (`distance ≤ rayon_victime + portee_machoire`) et qui n'est pas plus grosse que `rayon_mordeur × rapport_taille_max`. Chaque victime, par identifiant croissant :

- perd `force_morsure × taille × dt` (au plus sa réserve ; `force_morsure` = 300 par défaut depuis le 2026-12-08) ;
- le mordeur en assimile la part `regime × rendement_predation` (rendement 0,9 par défaut depuis le 2026-12-08), sans dépasser `energie_max` ; le reste va au réservoir ;
- si la réserve de la victime tombe à 0, elle est **tuée** : la part `regime × rendement_predation` de l'énergie de son corps va au mordeur (dans la limite d'`energie_max`), le reste de cette part reste dans le corps et devient une carcasse, le non-assimilable va au réservoir. La cause de la mort est notée (`tuee_par`) et le mordeur compte une proie tuée.

Une créature tuée ne dépense plus rien, vieillit encore de ce pas, puis meurt comme une autre (carcasse, archive). Plusieurs mordeurs peuvent mordre la même victime dans un pas, dans l'ordre des identifiants. Le cycle fermé tient exactement.

### Mutations

Avec la prédation, quatre mutations s'ajoutent à la fin de l'ordre de l'étape 5a (les tirages précédents sont inchangés) : perturber la taille de la mâchoire (`proba_perturber_machoire`, bruit `ecart_type_machoire × 0,8`, bornée), perturber le régime (`proba_perturber_regime`, bruit `ecart_type_regime`, borné), puis ajouter une mâchoire de taille uniforme (`proba_ajouter_machoire`) ou, s'il y en a une, la retirer (`proba_retirer_machoire`).

### Plancher

Le plancher ne réensemence que des herbivores de l'archive, sauf avant `evolution.plancher_predateurs_jusqu_a` secondes simulées (0 par défaut : protocole spontané ; 28 800 avec `--population-depart` : protocole amorcé ; 3 600 à l'origine, puis 14 400). Les réensemencements sont comptés par classe.

**Plancher des carnivores** (étape 14 bis, après le plancher) : avant `plancher_predateurs_jusqu_a`, s'il y a moins de `evolution.carnivores_min` carnivores vivants (5 dans `config/predation.toml`, 0 par défaut), des carnivores naissent par réensemencement, même si la population est au-dessus de `population_min`. Génome tiré parmi les carnivores de l'archive, sinon parmi ceux de la population de départ ; aucun tirage quand `carnivores_min` vaut 0.

### Atelier

- `config/predation.toml` : le monde d'évolution de l'étape 5a avec `[predation] actif = true`.
- `evoluer --population-depart fichier.json:N` (répétable) : la population de départ est faite de clones (protocole amorcé). `stats.csv` ajoute les colonnes par classe, le régime et sa répartition, morsures, morts de faim et tuées, énergie de la prédation.
- `config/predation.toml` est un monde dense : 100 × 100, même débit de nourriture que l'étape 5a, 30 000 d'énergie.
- `fuite` : 20 clones d'une proie contre 3 clones d'un prédateur figé, sans reproduction, prédation active, dans `config/fuite.toml` (le monde dur en 100 × 100) ; durée de vie moyenne et part tuée.
- `tournoi` : meilleure proie et meilleur prédateur de chaque époque de 4 h d'une réplique, puis matrice des `fuite` croisées.
- `comparer --duree` et `config/comparaison-dure.toml` : la mesure de l'étape 5a dans un monde moins riche, qui ne sature plus.

### Rejeu

Format version 3 (`docs/FORMAT-REJEU.md`) : `predation` et `nombre_canaux` dans l'en-tête, mâchoire, régime et proies tuées dans la description, événement Morsure, cause de la mort. La visionneuse dessine les crocs, colore par régime, montre un éclair à chaque morsure, la classe et les proies tuées dans le panneau, et la population par classe.

## Étape 5c — Climat et refuges (gradient nord-sud)

Le détail et les raisons sont dans `docs/Etape-5c.md`. Tout est gouverné par `gradient_nord_sud` (`g`, dans [0 ; 1[, 0 par défaut) : à 0, le monde est exactement celui de l'étape 5b (mêmes tirages, mêmes empreintes).

### Gradient

- Le nord est en haut (`y = hauteur`), le sud en bas (`y = 0`).
- Concerne les granules qui naissent du réservoir (départ et repousse), **pas les granules de carcasse**. Le débit et l'énergie totale ne changent pas : seule la répartition change.
- `x` reste uniforme entre les marges. Pour `y`, avec `t = (y − marge) / (hauteur − 2 × marge)`, la densité est proportionnelle à `1 + g × (1 − 2t)` : `1 + g` fois la moyenne au sud, `1 − g` au nord.
- Tirage : un seul nombre `u` uniforme dans [0 ; 1[, puis `t = 2u / ((1 + g) + √((1 + g)² − 4 g u))` (inverse de la fonction de répartition `t + g × (t − t²)`, écrite sans division par `g`). Le refus des chevauchements et les 1 + 10 tirages ne changent pas.
- Une valeur hors de [0 ; 1[ est refusée à la validation.

### Fourrés (deuxième passage, les refuges)

Le détail et les raisons sont dans `docs/Etape-5c-refuges.md`. Liste `[[fourres]]` de la configuration, vide par défaut : sans fourré, le monde est exactement celui d'avant (mêmes tirages, mêmes empreintes).

- Un fourré : `centre = [x, y]`, `cote` (extérieur), `epaisseur` des murs, `passage` (largeur de l'ouverture au milieu de chaque côté). Le cœur le découpe en 8 obstacles rectangulaires alignés sur les axes.
- Validation : valeurs finies et strictement positives, `passage` < `cote − 2 × epaisseur`, enclos entièrement dans le monde, pas de chevauchement entre deux enclos (se toucher est permis).
- Corps (créatures et billes) : après la contrainte des murs du monde, chaque corps qui touche un obstacle est replacé contre lui et sa vitesse vers l'obstacle est renvoyée avec `restitution_murs` ; on recommence tant qu'il en touche un, 8 passes au plus (un corps coincé entre les deux coins d'un passage trop étroit recule au lieu de passer). Un corps dont le centre est dans un obstacle sort par le côté le plus proche.
- Placement des corps (départ, réensemencement, billes) : nouveau tirage tant que le corps touche un obstacle, 100 tirages au plus (le dernier est gardé). Les nouveau-nés sont placés comme avant ; la collision les sort d'un mur au pas suivant.
- Granules (départ, repousse, carcasses) : une position qui touche un obstacle est refusée comme une position qui chevauche une granule (même limite de 1 + 10 tirages).
- La vue et la morsure ne changent pas : les murs ne cachent rien, et leur épaisseur (2 dans la démo) dépasse de loin la portée de la mâchoire (0,3).
- Avec `rapport_taille_max` = 0,8 et un rayon minimal de 1,0, tout prédateur capable de mordre a un diamètre d'au moins 2,5 : un passage de 2,3 en fait un refuge absolu.

### Bilan d'énergie (troisième passage, diagnostic des prédateurs)

Le détail et les raisons sont dans `docs/Etape-5c-diagnostic.md`. **Mesure seulement** : aucune règle ne lit ces compteurs, ils ne font aucun tirage et n'entrent pas dans l'empreinte.

- Chaque créature tient un bilan depuis sa naissance (module `bilan`) : pas et réserve de naissance ; gains par source (proies mordues, granules de carcasse, granules ordinaires) ; énergie prise par des mordeurs ; dépenses (total exact, et détail approché par poste : corps, yeux, cerveau, mâchoire, déplaceurs, ramené à ce qui a été prélevé quand la réserve ne suffit pas) ; énergie versée pour ses naissances (réserve et corps du petit, coût de reproduction) ; pas de la première et de la dernière morsure qui a rapporté.
- À tout instant, au millième : réserve de naissance + gains − pris par les mordeurs − dépenses − versé aux petits = réserve.
- Sur demande (`activer_bilans_morts`), le monde garde un relevé de chaque créature qui meurt (pas, cause : faim ou tuée, classe, génération, rayon, mâchoire, régime, âge, proies tuées, descendants, bilan) ; l'appelant le prend avec `prendre_bilans_morts`. `bilans_vivantes` donne le même relevé pour les créatures vivantes.
- Le relevé compte aussi les **proies à portée** : créatures vivantes de rayon au plus `rapport_taille_max` fois celui de la créature, à une distance (centre à centre) au plus égale à la portée de son œil le plus long.

### Croissance des petits (quatrième passage, choix C)

Le détail et les raisons sont dans `docs/Etape-5c-croissance.md`. Section `[croissance]` : `fraction_naissance` (`f`, dans ]0 ; 1], 1 par défaut) et `duree` (`T`, en secondes, 0 par défaut). À `f` = 1, tout le monde naît adulte et le monde est exactement celui d'avant (mêmes tirages, mêmes empreintes).

- Un petit né d'une reproduction est **juvénile** : il naît au rayon `f × rayon_adulte` (le gène `rayon`), placé derrière son parent à ce rayon. Les créatures de départ et réensemencées naissent adultes.
- **10 bis. Croissance** (après les dépenses, où l'âge avance) : chaque juvénile vivant prend le rayon `rayon_adulte × (f + (1 − f) × min(a / T, 1))`, où `a` est son âge en secondes ; à `a ≥ T`, il a exactement le rayon du gène et n'est plus juvénile.
- Le rayon actuel vaut pour les collisions, la morsure (comme victime : mordu si son rayon actuel ≤ `rayon_mordeur × rapport_taille_max` ; comme mordeur : selon son rayon actuel), la vue des autres (canaux « petite créature » et « danger »), le disque des carcasses et le relevé des bilans. Les déplaceurs et la bouche sont au bord du corps actuel ; les yeux restent au centre.
- La masse, les coûts et l'énergie du corps sont ceux de l'adulte dès la naissance : le parent paie le corps entier, et la croissance ne déplace aucune énergie (cycle fermé inchangé). Le moment d'inertie suit le rayon actuel : un juvénile tourne plus vite.
- Un juvénile ne se reproduit pas.
- Les statistiques de rayon (`rayon_moyen`, rayons par bande) restent celles du gène.
- Validation : `f` dans ]0 ; 1], `T` fini et positif ou nul, et strictement positif si `f` < 1.
- Mesures (aucune règle ne les lit, hors de l'empreinte) : le monde compte les créatures tuées alors qu'elles étaient juvéniles (`morts_tuees_juveniles`) ; le relevé des bilans dit si la créature était juvénile et, pour une créature tuée, donne son tueur tel qu'il était à ce pas : classe, rayon actuel, juvénile ou non (le mordeur est encore dans la liste au moment du relevé, avant le compactage). `stats.csv` gagne `juveniles_herbivores`, `juveniles_carnivores` et `tuees_juveniles` ; `bilans-carnivores.csv` gagne `juvenile` (0 ou 1).
- Rejeu, format version 4 (`docs/FORMAT-REJEU.md`) : le rayon actuel de chaque créature dans chaque image. La version 3 se lit encore (rayon de la naissance). La visionneuse dessine chaque corps au rayon de l'image, organes mis à l'échelle ; elle ne calcule pas la croissance.

### Reconnaître les siens (cinquième passage, choix 2)

Le détail et les raisons sont dans `docs/Etape-5c-reconnaitre-les-siens.md`. Champ `predation.epargner_sa_lignee`, faux par défaut (le monde d'avant, mêmes empreintes).

- Quand il est vrai, une créature **ne mord pas** une créature de sa **lignée** (même fondateur), quelle que soit sa classe. Les autres conditions de la morsure ne changent pas.
- Une seule condition sert à la morsure, aux deux canaux de la vue et au relevé (`ConfigPredation::peut_mordre`) : rayon de la victime ≤ `rayon_mordeur × rapport_taille_max`, et pas de la même lignée quand la règle est active. Une créature de sa lignée n'est donc ni une « petite créature » ni un « danger », ni une proie à portée dans le relevé.
- Une morsure refusée n'a pas lieu : aucune énergie ne bouge.
- Mesure (hors de l'empreinte) : le tueur d'une créature tuée dit s'il est de sa lignée ; colonne `tueur_meme_lignee` (0 ou 1) de `bilans-carnivores.csv`.
- Le format de rejeu ne change pas.
