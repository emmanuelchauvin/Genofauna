# Genofauna — Glossaire

Vocabulaire du projet. Ces termes sont utilisés tels quels, en français, dans le code (noms de types et de fonctions métier), les commentaires et la documentation.

| Terme | Définition | Dans le code |
| --- | --- | --- |
| **Monde** | L'espace 2D simulé, continu et fermé par des murs. | `Monde` |
| **Pas** | Une avancée de la simulation d'une durée fixe (`pas_de_temps`, 1/30 s par défaut). | `Monde::pas()` |
| **Entité** | Tout ce qui occupe le monde : créature ou granule de nourriture. | — |
| **Créature** | Entité vivante dotée d'un corps, d'un cerveau et d'une énergie. | `Creature` |
| **Granule** | Unité de nourriture contenant de l'énergie. | `Granule` (étape 2) |
| **Énergie** | Ressource limitée du monde. Bouger, percevoir et se reproduire en coûtent ; manger en rapporte. Une créature meurt quand son énergie tombe à zéro. | `energie` |
| **Génome** | La recette d'une créature : son corps (rayon, paires d'yeux, déplaceurs) et son cerveau (biais, neurones cachés, câbles). Une donnée versionnée, sans logique de simulation, transmise avec mutations à la reproduction ; écrite en JSON par l'atelier. | `Genome` |
| **Organe** | Partie du corps ayant une fonction. Cinq types : collecteur (bouche), générateur (reproduction), déplaceur (propulsion), tueur (attaque), capteur (perception, l'œil). Le corps est décrit par une liste d'organes placés dans le repère de la créature (le plan du corps). | `Organe`, `PlanCorps` |
| **Cerveau** | Réseau de neurones (capteurs, cachés, actions) reliés par des câbles pondérés. | `Cerveau` |
| **Câble** | Connexion pondérée entre deux neurones. | `Cable` |
| **Mutation** | Modification aléatoire du génome d'un petit à sa naissance : perturbation des gènes du corps, des poids et des biais, ajout ou désactivation d'un câble, insertion d'un neurone, ajout ou retrait d'une paire d'yeux. Tirée avec le générateur du petit, donc déterministe. | `muter` (module `mutation`) |
| **Espèce** | Groupe de créatures aux génomes proches. | `Espece` |
| **Atelier** | Le simulateur sans rendu où se fait l'évolution (`genofauna-lab`). | `genofauna-lab` |
| **Graine** | Nombre qui initialise le générateur aléatoire et rend une simulation reproductible. | `graine` |
| **Bille d'essai** | Entité mobile sans cerveau, poussée par une force aléatoire, qui sert à tester la physique, les collisions et les performances avant l'arrivée des créatures. | `BilleEssai` |
| **Corps physique** | Ce qui fait bouger une entité : position, vitesse, orientation, vitesse angulaire, masse, rayon, et les forces reçues pendant le pas. | `CorpsPhysique` |
| **Grille spatiale** | Découpage du monde en cellules carrées pour retrouver vite les entités proches d'un point, sans parcourir tout le monde. | `GrilleSpatiale` |
| **Budget d'énergie** | `energie_totale_max` : l'énergie totale du monde, constante. La nourriture ne repousse qu'avec l'énergie libre du réservoir. | `energie_totale_max` |
| **Réservoir** | Énergie libre du monde, pas encore repoussée en granules. Au démarrage, il contient tout le budget d'énergie ; les dépenses des créatures y retournent. | `Monde::reservoir()` |
| **Carcasse** | Granules déposées autour du corps d'une créature morte, faites de l'énergie qu'elle portait encore (essentiellement l'énergie de son corps). Le reliquat retourne au réservoir. | `energie_corps` |
| **Œil** | Organe capteur : renvoie, pour chaque canal de perception, une intensité dans [0, 1] selon la distance et l'alignement de la chose vue. | `TypeOrgane::Oeil` |
| **Déplaceur** | Organe de propulsion : pousse le corps vers l'avant selon sa commande (0 = arrêt, 1 = pleine poussée) ; placé sur un flanc, il fait aussi tourner. | `TypeOrgane::Deplaceur` |
| **Bouche** | Organe collecteur : mange les granules dont le centre passe dans son rayon de capture. | `TypeOrgane::Bouche` |
| **Canal de perception** | Sorte de chose qu'un œil sait voir. Un seul à l'étape 3 : la nourriture ; viendront proie, prédateur, mur, humain. | `Canal` |
| **Biais** | Valeur constante ajoutée à l'entrée d'un neurone de sortie : il commande quelque chose même sans rien percevoir. | `Cerveau::biais` |
| **Cerveau de Braitenberg** | Cerveau câblé à la main : chaque œil excite le déplaceur du côté opposé (câblage croisé), avec un biais qui fait avancer. La créature tourne vers la nourriture et fonce dessus. | `Cerveau::braitenberg()` |
| **Empreinte** | Nombre qui résume tout l'état du monde ; deux mondes identiques ont la même empreinte. Sert à vérifier le déterminisme. | `Monde::empreinte()` |
| **Repousse** | Apparition progressive de nouvelles granules, au débit `debit_nourriture`, dans la limite du budget d'énergie. | `debit_nourriture` |
| **Rejeu** | Enregistrement d'une simulation, écrit par l'atelier (fichier `.gfrj`), que la visionneuse relit sans exécuter aucune règle du monde. | `Rejeu`, `Enregistreur` |
| **Image** | État du monde enregistré dans un rejeu après un pas donné : créatures, billes, résumé, et les événements survenus depuis l'image précédente. | `ImageRejeu` |
| **Événement** | Ce qui se passe pendant un pas et que le rejeu doit transmettre : apparition ou retrait d'une granule, naissance, repas, mort. Noté seulement par un monde journalisé. | `Evenement` |
| **Empreinte de contrôle** | Empreinte du monde enregistrée dans le rejeu (toutes les 300 images et à la fin), pour vérifier qu'une nouvelle simulation redonne le même rejeu. | `EmpreinteControle` |
| **Visionneuse** | Le programme Unity qui rejoue un rejeu, vu de dessus, et permet d'inspecter une créature. Elle lit et affiche ; elle n'exécute aucune règle du monde. | `VisionneuseRejeu` |
| **Instantané** | Copie de l'ensemble des granules à une image, gardée par la visionneuse (toutes les 10 s simulées) pour se déplacer vite dans le temps. | `Rejeu.Instantane` |

Les noms de types n'ont pas d'accents (`Creature`, `Espece`, `Cable`) ; les commentaires et la documentation, si.
| **Génération** | Nombre d'ancêtres d'une créature jusqu'à son fondateur : 0 pour une créature née au démarrage ou par réensemencement, celle du parent + 1 sinon. | `Creature::generation` |
| **Parent** | La créature qui a donné naissance à une autre (et payé sa naissance). Aucun pour une créature née au démarrage ou par réensemencement. | `Creature::parent` |
| **Fondateur** | L'ancêtre le plus ancien d'une créature : celle née au démarrage ou par réensemencement dont elle descend. | `Creature::fondateur` |
| **Lignée** | Toutes les créatures qui ont le même fondateur. La visionneuse peut leur donner une même couleur. Avec la règle « reconnaître les siens » (étape 5c), une créature ne mord pas sa lignée. | `predation.epargner_sa_lignee` |
| **Archive** | Les génomes des 50 créatures mortes ayant laissé le plus de descendants directs ; le plancher y puise ses génomes. | `Monde::archive()` |
| **Réensemencement** | Naissance d'une créature sans parent, quand la population passe sous le plancher (`population_min`) ; son génome vient de l'archive. Chaque réensemencement est compté. | `OrigineCreature::Reensemencement` |
| **Réplique** | Une évolution complète lancée avec sa propre graine ; `evoluer` en lance plusieurs en parallèle, chacune dans son dossier `replique-<graine>`. | `--repliques` |
| **Fenêtre de rejeu** | Rejeu d'un morceau d'une longue simulation (2 min au début de chaque heure, 5 min à la fin), qui commence au pas `pas_debut` avec les créatures déjà vivantes. | `fenetre-<heure>.gfrj` |
| **Neurone caché** | Neurone du cerveau qui n'est ni une entrée ni une sortie, créé par la mutation « insérer un neurone » ; activation `tanh`, un biais. | `NeuroneCache` |
| **Mâchoire** | Organe d'attaque, présent ou non dans le génome, avec une taille de 0,2 à 1 : à l'avant du corps, elle mord les créatures qui la touchent et qui ne sont pas plus grosses. Elle a un prix par seconde. | `Machoire`, `Genome::machoire` |
| **Régime** | Gène de 0 à 1 : la part d'une granule qui n'est pas assimilée (0 = herbivore pur, tout est assimilé ; 1 = carnivore pur, rien), et la part de ce qui est pris en mordant qui peut l'être (multipliée par le rendement de prédation). | `Genome::regime` |
| **Rendement de prédation** | Part maximale de l'énergie prise à une victime qu'un carnivore pur assimile (0,9 par défaut depuis le 2026-12-08, 0,7 à l'origine) ; le reste va au réservoir. | `rendement_predation` |
| **Charognes** | Règle de la prédation (depuis le 2026-12-08) : une granule de carcasse se digère comme une plante pour la part herbivore du régime et comme de la viande pour la part carnivore. | `carcasse_comme_viande` |
| **Morsure** | À chaque pas, une créature à mâchoire prend `force_morsure × taille × dt` d'énergie à chaque victime à portée ; si la victime tombe à 0, elle est tuée et son corps est mangé. | `Evenement::Morsure` |
| **Canal danger** | Canal de perception (prédation active) qui voit les créatures armées capables de me mordre (pas plus petites que moi au rapport de taille près). | `Canal::Danger` |
| **Canal petite créature** | Canal de perception (prédation active) qui voit les créatures que je pourrais mordre (pas plus grosses que moi au rapport de taille près). | `Canal::PetiteCreature` |
| **Herbivore / Omnivore / Carnivore** | Classes d'une créature, pour les statistiques seulement : herbivore sans mâchoire ou avec un régime < 0,3 ; omnivore avec mâchoire et régime de 0,3 à 0,7 ; carnivore avec mâchoire et régime ≥ 0,7. | `Classe` |
| **Protocole spontané** | Évolution avec la prédation partant du génome de départ, sans aide : la prédation doit apparaître par mutation. | `evoluer --config config/predation.toml` |
| **Protocole amorcé** | Évolution avec la prédation partant de 95 proies évoluées de l'étape 5a et de 5 prédateurs écrits à la main ; les prédateurs ne sont plus réensemencés après les 8 premières heures (la première heure à l'origine, puis 4 h). | `--population-depart` |
| **Tournoi** | Mesure de course aux armements : la meilleure proie et le meilleur prédateur de chaque époque de 4 h s'affrontent avec `fuite` ; la matrice montre qui tue qui. | `genofauna-lab tournoi` |
| **Gradient nord-sud** | Répartition inégale de la nourriture (étape 5c) : les granules qui naissent du réservoir sont `1 + g` fois plus denses que la moyenne au sud (en bas) et `1 − g` fois au nord (en haut). Même quantité totale qu'un monde homogène. | `gradient_nord_sud` |
| **Refuge** | Zone où les proies survivent mieux qu'ailleurs parce que les prédateurs ne peuvent pas y vivre durablement (étape 5c : le nord pauvre, peut-être) ; elle permet aux proies de recoloniser le reste du monde. | — |
| **Bande** | Pour les mesures de l'étape 5c : un tiers de la hauteur du monde, **nord** (en haut), **milieu** ou **sud** (en bas). Une créature ou une granule appartient à la bande de son centre. Sans effet sur la simulation. | `Bande`, colonnes `nord_…`, `milieu_…`, `sud_…` de `stats.csv` |
| **Fourré** | Refuge construit (étape 5c, deuxième passage) : un enclos carré dont chaque côté est percé d'un passage étroit, assez large pour une petite proie, trop étroit pour un prédateur capable de la mordre. | `Fourre`, sections `[[fourres]]` |
| **Obstacle** | Rectangle immobile qui arrête les corps et ne reçoit jamais de granule ; il ne cache rien à la vue. Chaque fourré en compte 8. | `Rectangle` (module `obstacles`) |
| **Bilan d'énergie** | Compte, depuis la naissance d'une créature, de ce qu'elle a gagné (proies, carcasses, plantes), dépensé (poste par poste) et donné à ses petits. Mesure seulement (étape 5c, diagnostic des prédateurs). | `BilanEnergie`, `BilanFinal` (module `bilan`) |
| **Croissance** | Règle de l'étape 5c (choix C) : un petit né d'une reproduction naît à une fraction de sa taille adulte et grandit en ligne droite jusqu'à elle en un temps fixe. Ni énergie ni hasard : seule la taille change. | `ConfigCroissance`, section `[croissance]` |
| **Juvénile** | Créature qui grandit encore (croissance). Plus petite que son adulte, elle peut être mordue par des prédateurs qui ne mordraient pas l'adulte ; elle ne se reproduit pas. | `Creature::en_croissance` |
