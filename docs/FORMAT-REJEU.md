# Format du fichier de rejeu (`.gfrj`), version 4

Le fichier de rejeu enregistre une simulation : l'atelier l'écrit (`run --rejeu`), la visionneuse Unity le relit et l'affiche sans exécuter aucune règle du monde.

Un rejeu peut commencer en cours de simulation : c'est une **fenêtre de rejeu** (`run --rejeu-debut P`). Sa première image décrit alors l'état du monde au pas P.

La version 4 (étape 5c, croissance des petits) ajoute à la version 3 le **rayon actuel** de chaque créature dans chaque image : un juvénile grandit, et la visionneuse ne recalcule pas la croissance (règle du monde). Le rayon de la description (événement naissance) est celui du corps au moment de l'événement : à la naissance d'un juvénile, son rayon de naissance.

La version 3 (étape 5b, prédation) ajoutait à la version 2 :
- dans l'en-tête, l'indicateur de prédation et le nombre de canaux de chaque œil ;
- dans la description d'une créature, sa mâchoire, son régime et ses proies tuées ;
- l'événement **morsure** ;
- dans l'événement **mort**, la créature qui l'a tuée.

La version 2 (étape 5a) ajoutait à la version 1 :
- le pas de début et l'indicateur d'évolution dans l'en-tête ;
- la portée et l'ouverture de chaque œil, la force de chaque déplaceur ;
- les neurones cachés et les câbles inactifs ;
- la lignée de chaque créature (parent, génération, fondateur, descendants) et son état au début d'une fenêtre.

Un fichier de version 3 se lit toujours : ses créatures gardent dans chaque image le rayon de leur dernière naissance lue (il n'y avait pas de croissance). Un fichier de version 1 ou 2 est refusé : il faut refaire le rejeu.

- Encodeur et décodeur de référence : `crates/genofauna-core/src/rejeu.rs`.
- Lecteur C# : `unity/GenofaunaViewer/Assets/Scripts/Visionneuse/LecteurRejeu.cs`.

## Conventions

| Type | Taille | Codage |
| --- | --- | --- |
| `u8`, `u16`, `u32`, `u64` | 1, 2, 4, 8 octets | entier non signé, **petit-boutiste** |
| `f32` | 4 octets | flottant IEEE 754 simple précision, petit-boutiste |
| `energie` | 8 octets | `i64` petit-boutiste, en **millièmes** d'unité (12,345 → 12345) |
| `vec2` | 8 octets | `f32` x, puis `f32` y |
| `texte` | 4 + n octets | `u32` n (longueur en octets), puis n octets UTF-8 |
| `liste_f32` | 2 + 4n octets | `u16` n, puis n `f32` |
| `id` | 8 octets | `u64` : identifiant d'entité (granule, créature, bille) |

## Structure générale

```
"GFRJ"            4 octets (signature)
version           u16 (= 4)
longueur_entete   u32
entete            longueur_entete octets
bloc*             suite de blocs
```

Chaque **bloc** :

```
type      u8
longueur  u32   (taille du contenu, en octets)
contenu   longueur octets
```

| Type | Bloc |
| --- | --- |
| `0x01` | Image |
| `0x02` | Empreinte de contrôle |
| `0xFF` | Fin (toujours le dernier bloc) |

Un lecteur **saute** un bloc de type inconnu grâce à sa longueur.

## En-tête

| Champ | Type | Sens |
| --- | --- | --- |
| `version_coeur` | texte | version de `genofauna-core` qui a écrit le fichier |
| `config_toml` | texte | configuration complète du monde (options de l'atelier appliquées), en TOML |
| `graine` | u64 | graine de la simulation (elle fait foi pour `rejeu-verifier`) |
| `pas_debut` | u64 | pas de la première image : 0 pour un enregistrement depuis le démarrage, P pour une fenêtre |
| `largeur`, `hauteur` | f32, f32 | dimensions du monde (u) |
| `pas_de_temps` | f32 | durée simulée d'un pas (s) |
| `pas_par_image` | u32 | k : une image tous les k pas |
| `energie_totale_max` | energie | budget d'énergie |
| `energie_par_granule` | energie | énergie d'une granule |
| `energie_max_creature` | energie | réserve maximale d'une créature |
| `rayon_granule` | f32 | rayon d'une granule (u) |
| `rayon_bille` | f32 | rayon d'une bille d'essai (u) |
| `evolution` | u8 | 1 si l'évolution est active (reproduction, mutations, plancher), 0 sinon |
| `predation` | u8 | 1 si la prédation est active (mâchoires, morsures), 0 sinon |
| `nombre_canaux` | u8 | canaux de chaque œil : 1 (nourriture), ou 3 avec la prédation (nourriture, petite créature, danger) |

Les champs après `pas_debut` répètent des valeurs de la configuration : la visionneuse n'a pas besoin de lire le TOML.

La configuration, la graine et le pas de début suffisent à refaire la simulation jusqu'à la fenêtre.

## Bloc image (`0x01`)

Une image est l'état du monde après le pas `pas`, avec les événements survenus depuis l'image précédente.

- L'image 0 (pas `pas_debut`) décrit l'état présent du monde par des événements : une naissance par créature vivante, puis une apparition par granule présente, par identifiant croissant.
  - Au pas 0, ce sont exactement les événements du démarrage : naissances, puis granules initiales.
  - Dans une fenêtre, ces naissances sont marquées `debut_fenetre` ; les apparitions donnent l'origine réelle de chaque granule (départ, repousse ou carcasse).
- Les images suivantes viennent tous les k pas à partir de `pas_debut`.
- Si la simulation s'arrête sur un pas qui n'est pas un multiple de k (extinction ou dernier pas), une dernière image est ajoutée pour ce pas.

```
pas                 u64
nombre_creatures    u32
creature*           (triées par id croissant)
    id              id
    position        vec2
    orientation     f32   (radians ; 0 = vers +x)
    rayon           f32   (rayon actuel du corps ; absent en version 3)
    energie         energie   (réserve, sans l'énergie du corps)
    entrees         liste_f32 (entrées du cerveau : intensités vues par les yeux)
    sorties         liste_f32 (sorties du cerveau : commandes des déplaceurs, 0..1)
nombre_billes       u32
bille*              (triées par id croissant)
    id              id
    position        vec2
nombre_evenements   u32
evenement*          (dans l'ordre où ils se sont produits)
resume
    nombre_granules     u32
    energie_granules    energie
    energie_creatures   energie   (réserve + corps des vivantes)
    reservoir           energie
```

`energie_granules + energie_creatures + reservoir = energie_totale_max`, exactement (cycle fermé).

### Événements

Chaque événement commence par un `u8` qui donne son type.

| Code | Événement | Contenu |
| --- | --- | --- |
| 1 | Apparition de granule | `id`, `position` vec2, `energie`, `origine` u8 (0 départ, 1 repousse, 2 carcasse) |
| 2 | Retrait de granule | `id` |
| 3 | Naissance | description de la créature (ci-dessous) |
| 4 | Repas | `creature` id, `granule` id, `energie` |
| 5 | Mort | `id`, `age` u64 (en pas), `granules_mangees` u64, `tuee_par` id (0 : morte de faim) |
| 6 | Morsure | `mordeur` id, `victime` id, `energie` (ce que perd la victime) |

Un **repas** est toujours suivi du **retrait** de la granule mangée. Pour savoir quelles granules sont présentes, un lecteur n'a donc qu'une règle à appliquer : ajouter à chaque apparition, enlever à chaque retrait.

Une **mort** est suivie des apparitions des granules de sa carcasse (origine 2).

Une **morsure** est notée à chaque pas où une mâchoire touche une victime. Si la victime en meurt, sa mort (avec `tuee_par`) vient après les morsures du même pas.

### Description d'une créature (événement Naissance)

```
id                  id
rayon               f32  (rayon au moment de l'événement ; ensuite, celui des images)
masse               f32
energie_corps       energie
nombre_organes      u16
organe*             (dans l'ordre du plan du corps)
    type            u8   (0 œil, 1 déplaceur, 2 bouche)
    position        vec2 (repère de la créature : avant = +x, gauche = +y ; pour le corps de ce rayon :
                         un lecteur la multiplie par rayon_image / rayon quand le corps a grandi)
    orientation     f32  (par rapport à l'avant, radians)
    portee          f32  (œil : distance de vision ; 0 sinon)
    demi_angle      f32  (œil : demi-ouverture du cône, radians ; 0 sinon)
    force           f32  (déplaceur : facteur de force_deplaceur ; 0 sinon)
hasard              u8   (1 : commandes tirées au hasard ; le réseau ci-dessous est alors vide)
nombre_entrees      u16  (E)
nombre_sorties      u16  (S)
nombre_caches       u16  (C : neurones cachés)
nombre_cables       u32
cable*              (tous les câbles, actifs ou non)
    source          u16  (neurone : entrées 0..E, sorties E..E+S, cachés E+S..E+S+C)
    cible           u16
    poids           f32
    actif           u8   (1 actif ; 0 inactif : ne transmet rien)
biais               liste_f32 (S + C valeurs : un par sortie, puis un par neurone caché)
parent              id   (0 : aucun, la créature est née au démarrage ou par réensemencement)
generation          u32  (0 pour un fondateur, celle du parent + 1 sinon)
fondateur           id   (ancêtre de la lignée, né au démarrage ou par réensemencement)
origine             u8   (0 départ, 1 reproduction, 2 réensemencement)
debut_fenetre       u8   (1 : la créature vivait déjà au début de la fenêtre)
age                 u64  (âge en pas au moment de l'événement)
granules_mangees    u64  (au moment de l'événement)
descendants         u32  (descendants directs au moment de l'événement)
machoire            f32  (taille de la mâchoire ; 0 sans mâchoire)
regime              f32  (0 herbivore pur … 1 carnivore pur)
proies_tuees        u32  (créatures tuées au moment de l'événement)
```

- Une vraie naissance a `debut_fenetre` = 0 et `age`, `granules_mangees`, `descendants` à 0.
- Une créature décrite au début d'une fenêtre (`debut_fenetre` = 1) garde son origine réelle ; `age`, `granules_mangees`, `descendants` et `proies_tuees` sont ceux du début de la fenêtre. Son âge au pas p de la fenêtre vaut `age + (p − pas_debut)`.
- Le k-ième œil (dans l'ordre des organes) alimente l'entrée k × `nombre_canaux` + canal. Les canaux sont, dans l'ordre : 0 nourriture, 1 petite créature, 2 danger ; sans prédation, il n'y a que le canal 0. La k-ième sortie commande le k-ième déplaceur.
- Le cerveau ne contient pas de cycle. Les valeurs des neurones cachés ne sont pas enregistrées dans les images.

## Bloc empreinte de contrôle (`0x02`)

```
image      u64   (numéro de l'image, 0 = première)
pas        u64
empreinte  u64   (empreinte complète du monde après ce pas)
```

L'atelier écrit un contrôle juste après les images 0, 300, 600… `rejeu-verifier` refait la simulation depuis le démarrage et compare. Pour une fenêtre, il refait d'abord tous les pas jusqu'à `pas_debut` (le contrôle de l'image 0).

## Bloc de fin (`0xFF`)

```
nombre_images     u64
pas_final         u64
empreinte_finale  u64
```

## Fichier incomplet

L'atelier écrit les blocs au fur et à mesure. Un fichier interrompu (arrêt de l'atelier, disque plein) se termine donc par un bloc incomplet, ou sans bloc de fin.

Le lecteur lit alors toutes les images complètes et donne un **avertissement** (« fichier tronqué » ou « bloc de fin absent »).

Les cas suivants sont des **erreurs** :
- signature absente ;
- version inconnue (dont l'ancienne version 1) ;
- en-tête incomplet ;
- bloc complet mais illisible ;
- nombre d'images du bloc de fin différent du nombre lu.

## Taille

- Rejeu de `config/comparaison.toml` (graine 42, 20 créatures, k = 1) : 19 245 images jusqu'à l'extinction au pas 19 244, soit **6,2 Mo**. La version 2 n'ajoute que quelques dizaines d'octets par naissance.
- Fenêtre de test de la visionneuse (`config/rejeu-test.toml`, avec la prédation, pas 900 à 1 500, au plus 20 créatures, k = 1) : 601 images, **305 Ko**.
