# Format du fichier de rejeu (`.gfrj`), version 1

Le fichier de rejeu enregistre une simulation : l'atelier l'écrit (`run --rejeu`), la visionneuse Unity le relit et l'affiche sans exécuter aucune règle du monde.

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
version           u16 (= 1)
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
| `largeur`, `hauteur` | f32, f32 | dimensions du monde (u) |
| `pas_de_temps` | f32 | durée simulée d'un pas (s) |
| `pas_par_image` | u32 | k : une image tous les k pas |
| `energie_totale_max` | energie | budget d'énergie |
| `energie_par_granule` | energie | énergie d'une granule |
| `energie_max_creature` | energie | réserve maximale d'une créature |
| `rayon_granule` | f32 | rayon d'une granule (u) |
| `rayon_bille` | f32 | rayon d'une bille d'essai (u) |
| `portee_oeil` | f32 | portée des yeux (u) |
| `demi_angle_oeil` | f32 | demi-angle du cône de vision (rad) |

Les champs après `config_toml` répètent des valeurs de la configuration : la visionneuse n'a pas besoin de lire le TOML.

## Bloc image (`0x01`)

Une image est l'état du monde après le pas `pas`, avec les événements survenus depuis l'image précédente.

- L'image 0 (pas 0) contient l'état de départ et les événements du démarrage : naissances, puis granules initiales.
- Les images suivantes viennent tous les k pas.
- Si la simulation s'arrête sur un pas qui n'est pas un multiple de k (extinction ou dernier pas), une dernière image est ajoutée pour ce pas.

```
pas                 u64
nombre_creatures    u32
creature*           (triées par id croissant)
    id              id
    position        vec2
    orientation     f32   (radians ; 0 = vers +x)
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
| 5 | Mort | `id`, `age` u64 (en pas), `granules_mangees` u64 |

Un **repas** est toujours suivi du **retrait** de la granule mangée. Pour savoir quelles granules sont présentes, un lecteur n'a donc qu'une règle à appliquer : ajouter à chaque apparition, enlever à chaque retrait.

Une **mort** est suivie des apparitions des granules de sa carcasse (origine 2).

### Description d'une créature (événement Naissance)

```
id                id
rayon             f32
masse             f32
energie_corps     energie
nombre_organes    u16
organe*           (dans l'ordre du plan du corps)
    type          u8   (0 œil, 1 déplaceur, 2 bouche)
    position      vec2 (repère de la créature : avant = +x, gauche = +y)
    orientation   f32  (par rapport à l'avant, radians)
hasard            u8   (1 : commandes tirées au hasard ; le réseau ci-dessous est alors vide)
nombre_entrees    u16
nombre_sorties    u16
nombre_cables     u32
cable*
    source        u16  (neurone : entrées 0..E, puis sorties E..E+S)
    cible         u16
    poids         f32
biais             liste_f32 (un par sortie)
```

Le k-ième œil (dans l'ordre des organes) alimente l'entrée k × (nombre de canaux) + canal. À l'étape 4, il n'y a qu'un canal (nourriture). La k-ième sortie commande le k-ième déplaceur.

## Bloc empreinte de contrôle (`0x02`)

```
image      u64   (numéro de l'image, 0 = première)
pas        u64
empreinte  u64   (empreinte complète du monde après ce pas)
```

L'atelier écrit un contrôle juste après les images 0, 300, 600… `rejeu-verifier` refait la simulation et compare.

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
- version inconnue ;
- en-tête incomplet ;
- bloc complet mais illisible ;
- nombre d'images du bloc de fin différent du nombre lu.

## Taille

Rejeu de `config/comparaison.toml` (graine 42, 20 créatures, k = 1) : 19 245 images jusqu'à l'extinction au pas 19 244, soit **6,2 Mo**.
