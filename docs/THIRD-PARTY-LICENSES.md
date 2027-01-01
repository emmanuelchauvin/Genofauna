# Licences tierces (Assets ouverts)

Les ressources ci-dessous proviennent exclusivement de sources placées dans le **domaine public (CC0 1.0 Universal)** et sont intégrées uniquement dans `unity/GenofaunaViewer/Assets/Resources/` pour le rendu 3D (aucun impact sur le cœur Rust `crates/genofauna-core`).

## Poly Haven — CC0 1.0 Universal

Source : <https://polyhaven.com/> — Licence : <https://creativecommons.org/publicdomain/zero/1.0/>

| Fichiers dans `Assets/Resources/Flore/` | ID Poly Haven | Usage |
|---|---|---|
| `EcorceDiff.jpg`, `EcorceNorm.jpg` | [`bark_brown_02`](https://polyhaven.com/a/bark_brown_02) | Écorce PBR des troncs et branches d’arbres |
| `FeuillesAtlas.png`, `FeuillesNorm.jpg` | [`jacaranda_tree`](https://polyhaven.com/a/jacaranda_tree) | Atlas *alpha-cutout* de feuillage (chênes, acacias, buissons) |
| `ConifereAtlas.png`, `ConifereNorm.jpg` | [`fir_tree_01`](https://polyhaven.com/a/fir_tree_01) | Atlas *alpha-cutout* de rameaux de conifères (sapins, sapins enneigés) |
| `FougereAtlas.png`, `FougereNorm.jpg` | [`fern_02`](https://polyhaven.com/a/fern_02) | Atlas *alpha-cutout* de frondes de fougères et palmes |
| `HerbeSavaneAtlas.png`, `HerbeVerteAtlas.png`, `HerbeNorm.jpg` | [`grass_medium_01`](https://polyhaven.com/a/grass_medium_01) | Atlas *alpha-cutout* de hautes herbes sèches/vertes et roseaux |

Les textures d’origine (`1k`) ont été redimensionnées (`512×512` pour les atlas de feuillage et normal maps, `512×512` JPG pour l’écorce) et les paires Diffuse/Alpha ont été fusionnées en PNG RGBA afin de limiter l’empreinte disque et VRAM.
